//! Descriptions of the built-in tools. Execution still passes through the policy broker.
use serde_json::{json, Value};

pub const NAMES: &[&str] = &[
    "fs.list",
    "fs.read_text",
    "fs.stat",
    "fs.checksum",
    "git.status",
    "git.diff",
    "git.log",
    "fs.stage_edit",
    "fs.search",
    "fs.search_text",
    "mcp.call",
    "csv.inspect",
    "math.calculate",
    "memory.propose",
    "user.clarify",
    "web.fetch",
    "knowledge.query",
    "artifact.read",
    "asura.delegate",
];

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}
pub fn plan_schema(
    resources: &[String],
    delegates: &[String],
    urls: &[String],
    documents: &[String],
    artifacts: &[String],
) -> Value {
    let string = json!({"type":"string","maxLength":512});
    let choice = |values: &[String]| json!({"type":"string","enum":values});
    let relative = json!({"anyOf":[string, object(
        json!({"step":{"type":"string"},"index":{"type":"integer","minimum":0,"maximum":49}}),
        &["step","index"]
    )]});
    let mut variants = Vec::new();
    let mut add = |name: &str, args: Value| {
        variants.push(object(
            json!({"key":string,"tool":{"type":"string","enum":[name]},
            "args":args,"depends_on":{"type":"array","items":string,"maxItems":8}}),
            &["key", "tool", "args", "depends_on"],
        ));
    };
    if !resources.is_empty() {
        let rid = choice(resources);
        for name in [
            "fs.list",
            "fs.read_text",
            "fs.stat",
            "fs.checksum",
            "git.status",
            "git.diff",
            "git.log",
        ] {
            add(
                name,
                object(
                    json!({"resource_id":rid,"relative":relative}),
                    &["resource_id", "relative"],
                ),
            );
        }
        add(
            "fs.stage_edit",
            object(
                json!({"resource_id":rid,"relative":relative,"instruction":string}),
                &["resource_id", "relative", "instruction"],
            ),
        );
        add(
            "fs.search",
            object(
                json!({"resource_id":rid,"relative":string,"query":string}),
                &["resource_id", "relative", "query"],
            ),
        );
        add(
            "fs.search_text",
            object(
                json!({"resource_id":rid,"relative":string,"query":string}),
                &["resource_id", "relative", "query"],
            ),
        );
        add(
            "csv.inspect",
            object(
                json!({"resource_id":rid,"relative":string}),
                &["resource_id", "relative"],
            ),
        );
    }
    add(
        "math.calculate",
        object(
            json!({"operation":{"type":"string","enum":["sum","mean","min","max"]},"values":{"type":"array","items":{"type":"number"}}}),
            &["operation", "values"],
        ),
    );
    add(
        "user.clarify",
        object(json!({"question":string}), &["question"]),
    );
    add("memory.propose", object(json!({"body":string}), &["body"]));
    if !urls.is_empty() {
        add("web.fetch", object(json!({"url":choice(urls)}), &["url"]));
    }
    if !documents.is_empty() {
        add(
            "knowledge.query",
            object(
                json!({"document_id":choice(documents),"query":string}),
                &["document_id", "query"],
            ),
        );
    }
    if !artifacts.is_empty() {
        add(
            "artifact.read",
            object(json!({"artifact_id":choice(artifacts)}), &["artifact_id"]),
        );
    }
    if !delegates.is_empty() {
        let mut args = json!({"agent_id":choice(delegates),"objective":string,"resources":{"type":"array","items":if resources.is_empty(){string.clone()}else{choice(resources)}}});
        let mut required = vec!["agent_id", "objective", "resources"];
        if !artifacts.is_empty() {
            args["artifacts"] = json!({"type":"array","items":choice(artifacts),"maxItems":16});
            required.push("artifacts");
        }
        add("asura.delegate", object(args, &required));
    }
    object(
        json!({"steps":{"type":"array","items":{"anyOf":variants},"maxItems":8}}),
        &["steps"],
    )
}

pub fn manifest() -> Value {
    let definitions = [
        (
            "fs.list",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            15,
            false,
        ),
        (
            "fs.read_text",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            15,
            false,
        ),
        (
            "fs.stat",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            15,
            false,
        ),
        (
            "fs.checksum",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            30,
            false,
        ),
        (
            "git.status",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            20,
            false,
        ),
        (
            "git.diff",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            20,
            false,
        ),
        (
            "git.log",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            20,
            false,
        ),
        (
            "fs.stage_edit",
            &["resource_id", "relative", "instruction"][..],
            "stage",
            "granted_directory",
            "manual",
            180,
            false,
        ),
        (
            "fs.search",
            &["resource_id", "relative", "query"][..],
            "read",
            "granted_directory",
            "safe",
            30,
            false,
        ),
        (
            "fs.search_text",
            &["resource_id", "relative", "query"][..],
            "read",
            "granted_directory",
            "safe",
            30,
            false,
        ),
        (
            "mcp.call",
            &["tool_id", "arguments"][..],
            "isolated_compute",
            "selected_mcp_tool",
            "manual",
            25,
            false,
        ),
        (
            "csv.inspect",
            &["resource_id", "relative"][..],
            "read",
            "granted_directory",
            "safe",
            15,
            false,
        ),
        (
            "math.calculate",
            &["operation", "values"][..],
            "compute",
            "none",
            "safe",
            5,
            false,
        ),
        (
            "user.clarify",
            &["question"][..],
            "ask",
            "user",
            "manual",
            5,
            false,
        ),
        (
            "memory.propose",
            &["body"][..],
            "suggest",
            "agent",
            "manual",
            5,
            false,
        ),
        (
            "web.fetch",
            &["url"][..],
            "network_read",
            "approved_url",
            "manual",
            40,
            true,
        ),
        (
            "knowledge.query",
            &["document_id", "query"][..],
            "read",
            "granted_document",
            "safe",
            15,
            false,
        ),
        (
            "artifact.read",
            &["artifact_id"][..],
            "read",
            "granted_artifact",
            "safe",
            15,
            false,
        ),
        (
            "asura.delegate",
            &["agent_id", "objective", "resources"][..],
            "delegate",
            "approved_agent",
            "manual",
            600,
            false,
        ),
    ];
    json!(definitions
        .iter()
        .map(|(name, args, effect, scope, retry, timeout, online)| {
            json!({"name":name,"version":1,"required_arguments":args,"effect":effect,
            "scope":scope,"retry_class":retry,"timeout_seconds":timeout,
            "requires_online_consent":online,"execution":"policy_broker"})
        })
        .collect::<Vec<_>>())
}
