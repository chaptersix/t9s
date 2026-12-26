//! A Temporal dev server shared by the tests that are running, plus the few
//! calls needed to put workflows on it in a given state.

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use tonic::transport::Channel;

use t9s::client::{GrpcTemporalClient, TemporalClient};
use t9s::proto::temporal::api::command::v1::command::Attributes;
use t9s::proto::temporal::api::command::v1::{
    Command as WorkflowCommand, CompleteWorkflowExecutionCommandAttributes,
    FailWorkflowExecutionCommandAttributes,
};
use t9s::proto::temporal::api::common::v1::{ActivityType, Payload, Payloads, WorkflowType};
use t9s::proto::temporal::api::enums::v1::CommandType;
use t9s::proto::temporal::api::failure::v1::Failure;
use t9s::proto::temporal::api::taskqueue::v1::TaskQueue;
use t9s::proto::temporal::api::workflowservice::v1::workflow_service_client::WorkflowServiceClient;
use t9s::proto::temporal::api::workflowservice::v1::{
    PollWorkflowTaskQueueRequest, RespondWorkflowTaskCompletedRequest,
    StartActivityExecutionRequest, StartWorkflowExecutionRequest,
};

const START_TIMEOUT: Duration = Duration::from_secs(60);

pub struct DevServer {
    process: Child,
    pub address: String,
}

impl Drop for DevServer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl DevServer {
    /// The running server, or a new one. It stops when the last test using it ends.
    pub fn shared() -> Arc<Self> {
        static SERVER: Mutex<Weak<DevServer>> = Mutex::new(Weak::new());
        let mut shared = SERVER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        shared.upgrade().unwrap_or_else(|| {
            let server = Arc::new(Self::start());
            *shared = Arc::downgrade(&server);
            server
        })
    }

    fn start() -> Self {
        let port = free_port();
        let process = cli()
            .args(["server", "start-dev", "--headless", "--log-level", "error"])
            .args(["--port", &port.to_string()])
            .args(["--http-port", &free_port().to_string()])
            .args(["--metrics-port", &free_port().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|err| panic!("can't run the Temporal CLI: {err}"));
        let mut server = Self {
            process,
            address: format!("127.0.0.1:{port}"),
        };
        let deadline = Instant::now() + START_TIMEOUT;
        while !server.is_healthy() {
            assert!(
                server.process.try_wait().unwrap().is_none(),
                "the dev server exited while starting"
            );
            assert!(Instant::now() < deadline, "the dev server didn't start");
            std::thread::sleep(Duration::from_millis(200));
        }
        server
    }

    /// Whether the `default` namespace is ready, the last thing to come up.
    fn is_healthy(&self) -> bool {
        cli()
            .args(["workflow", "list", "--address", &self.address])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// t9s's own client.
    pub async fn client(&self) -> Arc<dyn TemporalClient> {
        let client =
            GrpcTemporalClient::connect(&self.address, "default".to_string(), None, None, None)
                .await
                .expect("t9s connects");
        Arc::new(client)
    }

    async fn api(&self) -> WorkflowServiceClient<Channel> {
        WorkflowServiceClient::connect(format!("http://{}", self.address))
            .await
            .expect("the test connects")
    }

    /// Start a workflow on a task queue of its own name. It stays running, since
    /// nothing polls that queue.
    pub async fn start_workflow(&self, id: &str, input: serde_json::Value) {
        self.api()
            .await
            .start_workflow_execution(StartWorkflowExecutionRequest {
                namespace: "default".to_string(),
                workflow_id: id.to_string(),
                workflow_type: Some(WorkflowType {
                    name: "TestWorkflow".to_string(),
                }),
                task_queue: Some(queue(id)),
                input: Some(json_payloads(&input)),
                request_id: uuid::Uuid::new_v4().to_string(),
                ..Default::default()
            })
            .await
            .expect("workflow starts");
    }

    pub async fn complete_workflow(&self, id: &str, result: serde_json::Value) {
        let attributes = CompleteWorkflowExecutionCommandAttributes {
            result: Some(json_payloads(&result)),
        };
        self.finish_workflow(
            id,
            CommandType::CompleteWorkflowExecution,
            Attributes::CompleteWorkflowExecutionCommandAttributes(attributes),
        )
        .await;
    }

    pub async fn fail_workflow(&self, id: &str, message: &str) {
        let attributes = FailWorkflowExecutionCommandAttributes {
            failure: Some(Failure {
                message: message.to_string(),
                source: "TestSDK".to_string(),
                ..Default::default()
            }),
        };
        self.finish_workflow(
            id,
            CommandType::FailWorkflowExecution,
            Attributes::FailWorkflowExecutionCommandAttributes(attributes),
        )
        .await;
    }

    /// Act as the worker for one workflow task.
    async fn finish_workflow(&self, id: &str, command: CommandType, attributes: Attributes) {
        let mut api = self.api().await;
        let mut poll = tonic::Request::new(PollWorkflowTaskQueueRequest {
            namespace: "default".to_string(),
            task_queue: Some(queue(id)),
            identity: "t9s-tests".to_string(),
            ..Default::default()
        });
        poll.set_timeout(Duration::from_secs(20)); // Required for a long poll
        let task = api
            .poll_workflow_task_queue(poll)
            .await
            .expect("a workflow task")
            .into_inner();
        assert!(!task.task_token.is_empty(), "no workflow task for {id}");
        api.respond_workflow_task_completed(RespondWorkflowTaskCompletedRequest {
            namespace: "default".to_string(),
            task_token: task.task_token,
            identity: "t9s-tests".to_string(),
            commands: vec![WorkflowCommand {
                command_type: command as i32,
                attributes: Some(attributes),
                ..Default::default()
            }],
            ..Default::default()
        })
        .await
        .expect("workflow finishes");
    }

    pub async fn start_activity(&self, id: &str, input: serde_json::Value) {
        self.api()
            .await
            .start_activity_execution(StartActivityExecutionRequest {
                namespace: "default".to_string(),
                activity_id: id.to_string(),
                activity_type: Some(ActivityType {
                    name: "TestActivity".to_string(),
                }),
                task_queue: Some(queue(id)),
                input: Some(json_payloads(&input)),
                start_to_close_timeout: Some(prost_types::Duration {
                    seconds: 600,
                    nanos: 0,
                }),
                request_id: uuid::Uuid::new_v4().to_string(),
                ..Default::default()
            })
            .await
            .expect("activity starts");
    }

    /// Create a schedule that won't fire by itself during a test.
    pub fn create_schedule(&self, id: &str) {
        let output = cli()
            .args(["schedule", "create", "--address", &self.address])
            .args(["--schedule-id", id, "--workflow-id", id])
            .args(["--type", "TestWorkflow", "--task-queue", id])
            .args(["--interval", "8760h"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

/// The Temporal CLI, without the user's own connection settings.
fn cli() -> Command {
    let path = std::env::var("TEMPORAL_CLI").unwrap_or_else(|_| "temporal".to_string());
    let mut command = Command::new(path);
    command.args(["--disable-config-file", "--disable-config-env"]);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("TEMPORAL_") {
            command.env_remove(name);
        }
    }
    command
}

/// An ID no other test uses.
pub fn unique(prefix: &str) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}-{}", &id[..8])
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn queue(name: &str) -> TaskQueue {
    TaskQueue {
        name: name.to_string(),
        ..Default::default()
    }
}

fn json_payloads(value: &serde_json::Value) -> Payloads {
    let metadata = [("encoding".to_string(), b"json/plain".to_vec())];
    Payloads {
        payloads: vec![Payload {
            metadata: metadata.into_iter().collect(),
            data: value.to_string().into_bytes(),
            ..Default::default()
        }],
    }
}
