//! Server status, health, scheduled tasks, updates and the Radarr process.

use radarr_core::models::{
    ApiInfoResource, DiskSpaceResource, HealthResource, SystemResource, SystemRestartResource,
    SystemShutdownResource, TaskId, TaskResource, UpdateResource,
};
use radarr_core::{RadarrClient, Received};
use serde::Serialize;

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "system";

args! {
    /// Arguments naming one scheduled task.
    pub struct TaskIdArgs {
        /// Scheduled task id.
        pub id: TaskId,
    }
}

/// Whether Radarr answered `/ping`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PingStatus {
    /// `ok` for a 2xx answer, `error` for any other answer, `unreachable`
    /// when no answer arrived.
    pub status: &'static str,
    /// The HTTP status Radarr answered with; absent when unreachable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
}

/// Shows the server's version and runtime.
#[derive(Debug)]
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = Received<SystemResource>;
    const SPEC: Spec = Spec::new(
        "get_system_status",
        "Get system status",
        "Show the server's version, OS and runtime",
        Policy::READ,
        views::SYSTEM_STATUS,
    )
    .cli(GROUP, "status")
    .shortcut("status")
    .mcp(
        "radarr_get_system_status",
        "Get Radarr's version, OS, runtime, database and start time.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Received<SystemResource>> {
        client.system().status().await
    }
}

cli!(Status, CliNoArgs, |_args| Ok(()));
mcp!(
    Status, McpNoArgs => Full<SystemResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Lists the active health-check warnings.
#[derive(Debug)]
pub struct Health;

impl Operation for Health {
    type Params = ();
    type Output = Vec<Received<HealthResource>>;
    const SPEC: Spec = Spec::new(
        "list_health_checks",
        "List health checks",
        "List the active health-check warnings",
        Policy::READ,
        views::HEALTH,
    )
    .cli(GROUP, "health")
    .mcp(
        "radarr_list_health_checks",
        "List Radarr's active health-check warnings and errors, each with its source and a wiki link.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<HealthResource>>> {
        client.system().health().await
    }
}

cli!(Health, CliNoArgs, |_args| Ok(());
    fn failed_check(output: &serde_json::Value) -> Option<String> {
        let errors = output
            .as_array()?
            .iter()
            .filter(|check| check.get("type").and_then(serde_json::Value::as_str) == Some("error"))
            .count();
        match errors {
            0 => None,
            1 => Some("health check reports 1 error".to_owned()),
            _ => Some(format!("health check reports {errors} errors")),
        }
    }
);
mcp!(
    Health, McpNoArgs => Items<Full<HealthResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Lists free and total space per mount.
#[derive(Debug)]
pub struct DiskSpace;

impl Operation for DiskSpace {
    type Params = ();
    type Output = Vec<Received<DiskSpaceResource>>;
    const SPEC: Spec = Spec::new(
        "list_disk_space",
        "List disk space",
        "List free and total space per mount on the Radarr host",
        Policy::READ,
        views::DISK_SPACE,
    )
    .cli(GROUP, "disk-space")
    .mcp(
        "radarr_list_disk_space",
        "List free and total bytes per mount on the Radarr host.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<DiskSpaceResource>>> {
        client.system().disk_space().await
    }
}

cli!(DiskSpace, CliNoArgs, |_args| Ok(()));
mcp!(
    DiskSpace, McpNoArgs => Items<Full<DiskSpaceResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Checks whether Radarr answers.
#[derive(Debug)]
pub struct Ping;

impl Operation for Ping {
    type Params = ();
    type Output = PingStatus;
    const SPEC: Spec = Spec::new(
        "ping_server",
        "Ping server",
        "Check whether Radarr answers, without reading the answer's body",
        Policy::READ,
        views::PING,
    )
    .cli(GROUP, "ping")
    .mcp(
        "radarr_ping_server",
        "Check whether Radarr is reachable: status is ok, error (with the HTTP status) or unreachable.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<PingStatus> {
        // A liveness probe reports a dead host as a result, not a failure, and
        // never parses the body: a reverse proxy may answer with HTML.
        match client.system().ping_status().await {
            Ok(status) => Ok(PingStatus {
                status: if (200..300).contains(&status) {
                    "ok"
                } else {
                    "error"
                },
                http_status: Some(status),
            }),
            Err(error) if unreachable(&error) => Ok(PingStatus {
                status: "unreachable",
                http_status: None,
            }),
            Err(error) => Err(error),
        }
    }
}

fn unreachable(error: &radarr_core::Error) -> bool {
    matches!(
        error,
        radarr_core::Error::Http(_) | radarr_core::Error::Timeout { .. }
    )
}

cli!(Ping, CliNoArgs, |_args| Ok(());
    fn runtime_error(output: &serde_json::Value) -> Option<String> {
        if output.get("status").and_then(serde_json::Value::as_str) == Some("ok") {
            return None;
        }
        Some(match output.get("httpStatus") {
            Some(status) => format!("Radarr answered the ping with HTTP {status}"),
            None => "Radarr did not answer the ping".to_owned(),
        })
    }
);
mcp!(
    Ping, McpNoArgs => PingStatus,
    |_args| Ok(((), ())),
    |output, _shape: ()| output,
);

/// Shows the API versions.
#[derive(Debug)]
pub struct ApiInfo;

impl Operation for ApiInfo {
    type Params = ();
    type Output = Received<ApiInfoResource>;
    const SPEC: Spec = Spec::new(
        "get_api_info",
        "Get API info",
        "Show the current and deprecated API versions",
        Policy::READ,
        views::API_INFO,
    )
    .cli(GROUP, "api-info")
    .mcp(
        "radarr_get_api_info",
        "Get the current and deprecated Radarr API versions.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Received<ApiInfoResource>> {
        client.system().api_info().await
    }
}

cli!(ApiInfo, CliNoArgs, |_args| Ok(()));
mcp!(
    ApiInfo, McpNoArgs => Full<ApiInfoResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Lists the scheduled tasks.
#[derive(Debug)]
pub struct Tasks;

impl Operation for Tasks {
    type Params = ();
    type Output = Vec<Received<TaskResource>>;
    const SPEC: Spec = Spec::new(
        "list_tasks",
        "List tasks",
        "List the scheduled tasks with their intervals and last and next runs",
        Policy::READ,
        views::TASKS,
    )
    .cli(GROUP, "tasks")
    .mcp(
        "radarr_list_tasks",
        "List Radarr's scheduled tasks with their interval, last run, next run and last duration.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<TaskResource>>> {
        client.system().tasks().await
    }
}

cli!(Tasks, CliNoArgs, |_args| Ok(()));
mcp!(
    Tasks, McpNoArgs => Items<Full<TaskResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one scheduled task.
#[derive(Debug)]
pub struct Task;

impl Operation for Task {
    type Params = TaskId;
    type Output = Received<TaskResource>;
    const SPEC: Spec = Spec::new(
        "get_task",
        "Get task",
        "Show one scheduled task",
        Policy::READ,
        views::TASK,
    )
    .cli(GROUP, "task")
    .mcp("radarr_get_task", "Get one scheduled task by id.");

    async fn call(
        client: &RadarrClient,
        id: TaskId,
    ) -> radarr_core::Result<Received<TaskResource>> {
        client.system().task(id).await
    }
}

cli!(Task, TaskIdArgs, |args| Ok(args.id));
mcp!(
    Task, TaskIdArgs => Full<TaskResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Restarts Radarr.
#[derive(Debug)]
pub struct Restart;

impl Operation for Restart {
    type Params = ();
    type Output = Received<SystemRestartResource>;
    const SPEC: Spec = Spec::new(
        "restart_server",
        "Restart server",
        "Restart Radarr; it answers before restarting",
        Policy::PROCESS_ACTION,
        views::LIFECYCLE,
    )
    .cli(GROUP, "restart")
    .mcp(
        "radarr_restart_server",
        "Restart Radarr. It answers before restarting and is unreachable for a while; call radarr_ping_server until it answers again.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Received<SystemRestartResource>> {
        client.system().restart().await
    }
}

cli!(Restart, CliNoArgs, |_args| Ok(()));
mcp!(
    Restart, McpNoArgs => Full<SystemRestartResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Shuts Radarr down.
#[derive(Debug)]
pub struct Shutdown;

impl Operation for Shutdown {
    type Params = ();
    type Output = Received<SystemShutdownResource>;
    const SPEC: Spec = Spec::new(
        "shutdown_server",
        "Shut down server",
        "Shut Radarr down; it answers before stopping",
        Policy::PROCESS_ACTION,
        views::LIFECYCLE,
    )
    .cli(GROUP, "shutdown")
    .mcp(
        "radarr_shutdown_server",
        "Shut Radarr down. It answers before stopping and stays down until someone starts it again.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Received<SystemShutdownResource>> {
        client.system().shutdown().await
    }
}

cli!(Shutdown, CliNoArgs, |_args| Ok(()));
mcp!(
    Shutdown, McpNoArgs => Full<SystemShutdownResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Lists the available application updates.
#[derive(Debug)]
pub struct Updates;

impl Operation for Updates {
    type Params = ();
    type Output = Vec<Received<UpdateResource>>;
    const SPEC: Spec = Spec::new(
        "list_updates",
        "List updates",
        "List the available application updates",
        Policy::SEARCH,
        views::UPDATES,
    )
    .cli(GROUP, "updates")
    .mcp(
        "radarr_list_updates",
        "List Radarr releases newer and older than the installed one, with their changes and whether each is installable.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<UpdateResource>>> {
        client.system().updates().await
    }
}

cli!(Updates, CliNoArgs, |_args| Ok(()));
mcp!(
    Updates, McpNoArgs => Items<Full<UpdateResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
