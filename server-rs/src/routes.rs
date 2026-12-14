use laravel::routing::Router;

use crate::drafts::{create_draft, delete_draft, list_drafts, read_draft, save_draft};
use crate::http::handlers::{bootstrap, csrf, mail_body, mail_state};
use crate::http::settings::{get_inbox_autopilot, put_inbox_autopilot};
use crate::mail_actions;
use crate::outbox;
use crate::providers;

pub fn api(route: &mut Router) {
    route.get("/api/csrf", csrf);
    crate::http::web_auth::routes(route);
    crate::http::desktop::routes(route);
    crate::contacts::routes(route);
    crate::calendar::routes(route);
    crate::mcp::routes(route);
    crate::logos::routes(route);
    crate::saved_views::routes(route);
    crate::workspace::routes(route);
    crate::workspace_backup::routes(route);
    crate::workspace_edits::routes(route);
    crate::rules::routes(route);
    crate::reply_reminders::routes(route);
    crate::attachments::routes(route);
    crate::agents::routes(route);
    crate::messages::routes(route);
    crate::notification_policy::routes(route);
    crate::imap_folders::routes(route);
    crate::history_import::routes(route);
    crate::auto_labels::routes(route);
    route.get("/api/bootstrap", bootstrap);
    route.get("/api/state", mail_state);
    route.get("/api/desktop/events", crate::events::subscribe);
    route.post("/api/sync", providers::sync);
    route.post("/api/accounts/imap", providers::accounts::connect);
    route.patch("/api/accounts/imap", providers::rename_imap_id);
    route.delete("/api/accounts/imap", providers::remove_imap_id);
    route.post(
        "/api/accounts/{id}/reconnect",
        providers::accounts::reconnect,
    );
    route.post("/api/storage/compact", crate::http::maintenance::compact);
    route.patch("/api/accounts/{id}", providers::rename);
    route.delete("/api/accounts/{id}", providers::remove);
    route.post("/api/oauth/google/start", providers::oauth::start);
    route.get("/api/oauth/google", providers::oauth::consent);
    route.get("/api/oauth/google/callback", providers::oauth::callback);
    providers::microsoft_oauth::routes(route);
    route.get("/api/messages/{id}/body", mail_body);
    route.get(
        "/api/messages/{id}/conversation",
        crate::workspace::conversation,
    );
    route.get(
        "/api/messages/{id}/attachments/{attachment_id}",
        crate::http::handlers::mail_attachment,
    );
    route.get("/api/messages/search", crate::search::search);
    route.patch("/api/messages/{id}", mail_actions::apply);
    route.post("/api/messages/batch", mail_actions::batch::apply_batch);
    route.patch("/api/messages/batch", mail_actions::apply_batch_id);
    route.delete("/api/rules/{id}", mail_actions::delete_rule);
    route.post("/api/messages/{id}/undo", mail_actions::undo);
    route.get("/api/inbox-autopilot", get_inbox_autopilot);
    route.put("/api/inbox-autopilot", put_inbox_autopilot);
    route.post("/api/config", crate::http::settings::save_config);
    route.get(
        "/api/compose-preferences",
        crate::http::settings::get_compose,
    );
    route.put(
        "/api/compose-preferences",
        crate::http::settings::put_compose,
    );
    route.put("/api/privacy-words", crate::http::settings::put_privacy);
    route.get("/api/accounts/{account_id}/drafts", list_drafts);
    route.post("/api/accounts/{account_id}/drafts", create_draft);
    route.get("/api/accounts/{account_id}/drafts/{id}", read_draft);
    route.put("/api/accounts/{account_id}/drafts/{id}", save_draft);
    route.delete("/api/accounts/{account_id}/drafts/{id}", delete_draft);
    route.post("/api/send", outbox::enqueue);
    route.get("/api/outbox", outbox::list);
    route.post("/api/outbox/{id}/send", outbox::submit);
    route.post("/api/outbox/{id}/reschedule", outbox::reschedule);
    route.post("/api/outbox/{id}/edit", outbox::edit);
    route.delete("/api/outbox/{id}", outbox::discard);
    route.post("/api/lifecycle/drain", outbox::drain);
    route.post("/api/lifecycle/hold", outbox::hold);
    route.post("/api/lifecycle/resume", outbox::resume);
}
