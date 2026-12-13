use std::env;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

const BASE_URL: &str = "https://api.infrai.cc";
// Canonical capability: metrics.report.

#[derive(Debug, Clone, PartialEq)]
enum ServiceError {
    MissingKey,
    Transport(String),
    Api { code: String, message: String },
    InvalidResponse(String),
}

#[derive(Debug, Clone)]
struct MaintenanceRequest { status: String }

#[derive(Debug, Clone)]
struct TenantDocument { verified: bool }

#[derive(Debug, Clone)]
struct InspectionReminder { days_until_due: i32 }

#[derive(Debug, Clone, PartialEq)]
enum WorkDecision { Escalate, Monitor }

fn decide_work(request: &MaintenanceRequest, document: &TenantDocument, reminder: &InspectionReminder) -> WorkDecision {
    if request.status == "open" && document.verified && reminder.days_until_due <= 7 {
        WorkDecision::Escalate
    } else { WorkDecision::Monitor }
}

fn json_string(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":\"", key);
    let start = body.find(&needle)? + needle.len();
    let tail = &body[start..];
    Some(tail.split('"').next()?.to_string())
}

fn call(method: &str, path: &str, payload: Option<&str>, key: &str) -> Result<String, ServiceError> {
    let mut command = Command::new("curl");
    command.args(["--silent", "--show-error", "--include", "--request", method,
        "--header", &format!("Authorization: Bearer {}", key),
        "--header", "Content-Type: application/json", "--url", &format!("{}{}", BASE_URL, path)]);
    if let Some(value) = payload { command.args(["--data", value]); }
    let output = command.output().map_err(|e| ServiceError::Transport(e.to_string()))?;
    if !output.status.success() { return Err(ServiceError::Transport(String::from_utf8_lossy(&output.stderr).into_owned())); }
    let raw = String::from_utf8_lossy(&output.stdout).into_owned();
    let body = raw.split("\r\n\r\n").last().unwrap_or(&raw);
    if body.contains("\"ok\":false") {
        let code = json_string(body, "code").unwrap_or_else(|| "API_ERROR".into());
        let message = json_string(body, "message").unwrap_or_else(|| "request rejected".into());
        return Err(ServiceError::Api { code, message });
    }
    if !body.contains("\"ok\":true") { return Err(ServiceError::InvalidResponse(body.to_string())); }
    Ok(body.to_string())
}

fn send_with_backoff(method: &str, path: &str, payload: Option<&str>, key: &str) -> Result<String, ServiceError> {
    for attempt in 0..3 {
        match call(method, path, payload, key) {
            Ok(body) => return Ok(body),
            Err(error) => {
                if attempt == 2 { return Err(error); }
                sleep(Duration::from_millis(200 * 2u64.pow(attempt)));
            }
        }
    }
    unreachable!()
}

fn main() -> Result<(), ServiceError> {
    let key = env::var("INFRAI_API_KEY").map_err(|_| ServiceError::MissingKey)?;
    let request = MaintenanceRequest { status: "open".into() };
    let document = TenantDocument { verified: true };
    let reminder = InspectionReminder { days_until_due: 5 };
    let decision = decide_work(&request, &document, &reminder);
    for (name, idempotency_key) in [
        ("maintenance_requests_open", "property-demo-2026-10-23-maintenance"),
        ("tenant_documents_verified", "property-demo-2026-10-23-documents"),
        ("inspection_reminders_due", "property-demo-2026-10-23-reminders"),
    ] {
        let report = format!(
            "{{\"name\":\"{}\",\"value\":1,\"type\":\"counter\",\"idempotency_key\":\"{}\"}}",
            name, idempotency_key
        );
        let _ = send_with_backoff("POST", "/v1/metrics/report", Some(&report), &key)?;
    }
    let usage = send_with_backoff("GET", "/v1/account/usage/timeseries", None, &key)?;
    println!("decision={:?}; business metrics and account usage share one chart; usage envelope received={}", decision, usage.contains("\"ok\":true"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_tenant_with_due_inspection_is_escalated() {
        let result = decide_work(&MaintenanceRequest { status: "open".into() }, &TenantDocument { verified: true }, &InspectionReminder { days_until_due: 7 });
        assert_eq!(result, WorkDecision::Escalate);
    }
}
