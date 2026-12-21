//! Original local procedures. Templates create drafts and confer no permissions.
use super::*;

pub(super) fn list() -> Value {
    let definitions: &[(&str,&str,&str,&[&str])] = &[
        ("repo-review","Repository review","Inspect the requested repository status and diff. Identify concrete issues, cite observed paths and lines, and report limitations. Do not modify files.",&["git.status","git.diff","fs.read_text"]),
        ("log-review","Log review","Read the selected log, identify recurring errors and their timestamps, and summarize evidence. Separate observations from possible causes.",&["fs.read_text","fs.search"]),
        ("document-summary","Document summary","Read the selected document. Summarize its main points, open questions and source references. Mark unsupported conclusions as uncertain.",&["fs.read_text"]),
        ("csv-analysis","CSV analysis","Inspect the selected CSV, report row counts and numeric summaries, and identify missing or nonnumeric values. Cite the file checksum.",&["csv.inspect","fs.checksum"]),
        ("folder-digest","Folder digest","List the granted folder, read only relevant selected files and produce a dated digest with source paths. Ask when selection is ambiguous.",&["fs.list","fs.read_text"]),
        ("research-brief","Research brief","Read the selected approved sources. Summarize findings with source links or document references and state gaps. Fetch only explicitly approved URLs.",&["web.fetch","knowledge.query"]),
        ("document-draft","Document draft","Use the provided source material to draft the requested document. Preserve factual references, flag missing information and leave the result for user review.",&["knowledge.query","artifact.read"]),
        ("email-draft","Email draft","Draft an email from the provided notes. Preserve the intended audience and requested tone. Flag missing details and leave the draft for review. Never send it.",&["fs.read_text"]),
        ("calendar-review","Calendar conflict review","Review the supplied calendar entries for overlapping times. State time zones and flag ambiguous dates. Suggest options for user review without changing events.",&["fs.read_text"]),
        ("meeting-summary","Meeting action summary","Summarize the supplied transcript into decisions, action items and open questions. Attribute owners and deadlines only when explicitly stated.",&["fs.read_text"]),
        ("numeric-review","Numeric review","Calculate the requested summary using the supplied numbers. Show the operation and inputs, and flag missing or ambiguous values.",&["math.calculate"]),
    ];
    json!(definitions.iter().map(|(id,name,instructions,tools)| {
        let fixture=if tools.contains(&"math.calculate") {
            json!({"tool":"math.calculate","args":{"operation":"sum","values":[2,3]},"expected":5.0})
        } else if tools.contains(&"fs.read_text") {
            json!({"tool":"fs.read_text","args":{"text":"sample note"},"expected":"sample note"})
        } else { Value::Null };
        let mut manifest=json!({"schema":"asuras.skill/v1","license":"MIT","instructions":instructions,"required_tools":tools,
            "inputs":["Explicitly selected source or task inputs"],"outputs":["Reviewable report"],
            "limits":{"max_steps":8}});
        if !fixture.is_null() {manifest["fixtures"]=json!([fixture]);}
        json!({"id":id,"name":name,"license":"MIT","manifest":manifest})
    }).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn templates_validate_and_fixtures_pass() {
        let templates = list();
        for item in templates.as_array().unwrap() {
            let body = item["manifest"].to_string();
            let manifest = validate_skill_body(&body).unwrap();
            controls::test_skill(&manifest).unwrap();
            assert_eq!(item["license"], "MIT");
        }
    }
}
