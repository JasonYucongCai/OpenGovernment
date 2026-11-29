# IWS News Monitor

A local Rust workbench for monitoring fixed NPR, BBC News, and CNN Lite feeds.
It stores bounded captures and worker activity in SQLite and exposes source
health, article search, and triage in a browser dashboard.

**[Setup and operation](SETUP_AND_OPERATION.md)** | [Scope and workflow](news_monitor_arsenal.md) | [License](LICENSE)

![News Monitor dashboard showing source and worker status](_representations/screenshots/dashboard.png)

The dashboard screenshot was captured without fetching news or invoking a
model. See the setup guide for separate worker and optional analysis setup.