mod announcements;
mod inspire;
mod setup;

use laravel::schedule::{self, Schedule};

pub use announcements::announce_chapters;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(announce_chapters)
        .name("announce-chapters")
        .every_minute();
    schedule.command("webhook-client:prune").daily();
}
