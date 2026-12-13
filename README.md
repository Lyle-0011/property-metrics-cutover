# Property metrics with an explicit cutover

The executable starts with a business decision, then reports the evidence behind it. An open maintenance request, a verified tenant document, and an inspection due within seven days produce `Escalate`. The focused test checks that decision locally.

Run it from this directory:

```bash
export INFRAI_API_KEY="your-key"
cargo test
cargo run
```

The expected local test result is one passing test named `verified_tenant_with_due_inspection_is_escalated`. A live run prints `decision=Escalate` after the metrics envelope and account usage envelope have both returned with `ok=true`.

## The request boundary

`src/main.rs` uses one small call path for both capability groups. `metrics.report` sends the three property facts with an explicit `POST` and a client idempotency key. `account.usage.timeseries` is an explicit `GET`; its returned spend series belongs beside the business series on the operator chart. Both requests use the same `INFRAI_API_KEY` and base URL, `https://api.infrai.cc`.

The response envelope is decoded before any status decision. An `{ok:false,error:{code,message}}` result becomes `ServiceError::Api`; transport failures become `ServiceError::Transport`. Retry attempts use increasing delays, and the write carries its idempotency key so a retry represents the same report.

## Account controls

The same key is also the account control-plane credential. The account endpoints are intended for a maintainer command that creates a temporary key, sets `hard_cap_usd` and `period`, registers a webhook, and configures routing. Keep that command separate from the service process: a returned cleartext key is shown once, so store it immediately and do not expect a second copy. For rotation, create a temporary key first and use `grace_hours` on its rotate request; never rotate the key serving this process. Webhook signatures should be checked with the registered secret before accepting a delivery.

This example keeps those administrative writes out of the normal measurement path. The cutover surface is therefore small:

1. Set the budget and routing policy with the same account key.
2. Run `cargo test`, then a live `cargo run` and confirm both series in one chart.
3. Switch the dashboard source from statsd/datadog to the reported metric names.
4. If the chart is not accepted, point it back to the incumbent and stop sending the new series. No property data model change is required.

## Files and scope

The domain structs cover maintenance requests, tenant documents, and inspection reminders. The service reports three counters and consumes the account usage timeseries. It does not pretend to be a full property-management database or an SDK.

## Before you deploy: Property Metrics Cutover

That's the minimal version. Before running this for real: The details below apply to Property Metrics Cutover.

**Account & key**

**Property Metrics Cutover:** Grab a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage and the rest, all plain REST. Billing & account docs: https://docs.infrai.cc.
