mod demo_reset;
mod inspire;

use laravel::config::Config;
use laravel::schedule::{self, Schedule};

use crate::config::demo::Demo;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    schedule.command("inspire").hourly();

    // The public demo starts again from its sample data at the start of every hour (UTC).
    if config.section::<Demo>().enabled {
        schedule.command("demo:reset").hourly();
    }
}
