# Kind Generator Pattern

This document describes the intended generator pattern for declaring Temporal resource Kinds
in a compact, consistent way. The goal is to make it easy to add new Kinds by declaratively
defining collection, detail, and operation behavior while keeping runtime behavior fully
compile-time and type-safe.

## Goals

- Reduce boilerplate when adding a new Kind.
- Ensure Kind declarations are centralized and consistent.
- Keep all behavior compile-time (no runtime config parsing).
- Preserve type safety (no dynamic invocation or stringly-typed dispatch).

## Design Overview

The generator is a `macro_rules!` macro named `kind!` that expands into:

- A `KindSpec` instance.
- Static `CollectionSpec` and `DetailSpec` definitions.
- An operation list (`OperationSpec`) and effect mapping (`OperationEffectSpec`).

The macro is designed to be declarative but still allow calling existing functions for
row rendering and effect mapping.

## Example Declaration

```rust
kind! {
  id: WorkflowExecution,
  label: "Workflows",

  collection {
    columns: WORKFLOW_COLUMNS,
    rows: workflow_rows,
    table_state: workflow_table_state,
  }

  detail {
    render: workflow_detail::render,
    tabs: ["Summary", "Input/Output", "History", "Pending", "Task queue"],
  }

  operations [
    { id: CancelWorkflow, label: "Cancel workflow", key: 'c', confirm: true, effects: workflow_cancel_effects },
    { id: TerminateWorkflow, label: "Terminate workflow", key: 't', confirm: true, effects: workflow_terminate_effects },
  ]
}
```

## Macro Expansion (Conceptual)

The macro expands into something like:

```rust
static WORKFLOW_COLLECTION: CollectionSpec = CollectionSpec { ... };
static WORKFLOW_DETAIL: DetailSpec = DetailSpec { ... };
static WORKFLOW_OPS: &[OperationSpec] = &[ ... ];
static WORKFLOW_OP_EFFECTS: &[OperationEffectSpec] = &[ ... ];

static WORKFLOW_SPEC: KindSpec = KindSpec {
  id: KindId::WorkflowExecution,
  label: "Workflows",
  collection: &WORKFLOW_COLLECTION,
  detail: Some(&WORKFLOW_DETAIL),
  operations: WORKFLOW_OPS,
};
```

## Input Types and Contracts

- `columns`: `&'static [Column]` (label, width, and the list width below which it hides)
- `rows`: `fn(&App) -> Option<Vec<Vec<Line<'static>>>>` (one cell per column; `None` while loading)
- `table_state`: `fn(&mut App) -> &mut TableState`
- `detail.render`: `fn(&App, &mut Frame, Rect)`
- `detail.tabs`: `&'static [&'static str]`
- `effects`: `fn(&OperationTarget, &App) -> Vec<Effect>`

## Effect Mapping

Each operation declares its effect mapping function. This keeps the operation registry
purely declarative while still allowing custom logic for special cases such as
pause/unpause based on current state.

## Why Macro Instead of Config

This project favors compile-time Rust declarations because:

- Existing list/detail rendering relies on typed data and functions.
- Effects are wired to concrete client methods.
- Performance and safety are priorities.

The macro enables config-like ergonomics without sacrificing Rust type safety.

## Next Steps

- Introduce the `kind!` macro in `src/kinds/macros.rs`.
- Migrate existing `KindSpec` declarations to the macro.
- Add tests to ensure macro expansions match expected specs.

## Example macro_rules! implementation

```rust
#[macro_export]
macro_rules! kind {
    (
        id: $id:ident,
        label: $label:expr,

        collection {
            columns: $columns:path,
            rows: $rows:path,
            table_state: $table_state:path,
        }

        detail {
            render: $render:path,
            tabs: [$($tabs:expr),* $(,)?],
        }

        operations [
            $(
                {
                    id: $op_id:ident,
                    label: $op_label:expr,
                    key: $op_key:expr,
                    confirm: $op_confirm:expr,
                    effects: $op_effects:path
                }
            ),+ $(,)?
        ]
    ) => {
        const DETAIL_TABS: &[&str] = &[$($tabs),*];

        static COLLECTION_SPEC: $crate::kinds::CollectionSpec = $crate::kinds::CollectionSpec {
            columns: $columns,
            rows: $rows,
            table_state: $table_state,
        };

        static DETAIL_SPEC: $crate::kinds::DetailSpec = $crate::kinds::DetailSpec {
            render: $render,
        };

        static OPERATIONS: &[$crate::kinds::OperationSpec] = &[
            $(
                $crate::kinds::OperationSpec {
                    id: $crate::kinds::OperationId::$op_id,
                    label: $op_label,
                    key: $op_key,
                    requires_confirm: $op_confirm,
                },
            )+
        ];

        static OP_EFFECTS: &[$crate::kinds::OperationEffectSpec] = &[
            $(
                $crate::kinds::OperationEffectSpec {
                    op: $crate::kinds::OperationId::$op_id,
                    kind: $crate::kinds::KindId::$id,
                    to_effects: $op_effects,
                },
            )+
        ];

        $crate::kinds::KindSpec {
            id: $crate::kinds::KindId::$id,
            label: $label,
            collection: &COLLECTION_SPEC,
            detail: Some(&DETAIL_SPEC),
            operations: OPERATIONS,
        }
    };
}
```
