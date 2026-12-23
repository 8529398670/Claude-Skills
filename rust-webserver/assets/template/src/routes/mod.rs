//! Every route, one file per area. A route is a function with `#[route(...)]`
//! above it; that is all it takes to exist.

mod account;
mod account_move;
mod admin;
mod api_keys;
mod appearance; // feature:appearance
mod changes;
mod files; // feature:files
mod instances;
mod invite_links; // feature:invite_links
mod jobs; // feature:jobs
mod join; // feature:invite_links
pub mod live_reload;
mod logs; // feature:logs
mod meta;
mod metrics; // feature:metrics
mod mirrors;
mod paging;
mod passwords; // feature:passwords
mod portal;
mod references;
mod sessions; // feature:sessions
mod settings; // feature:settings
mod shortcuts; // feature:shortcuts
mod sign_in;
mod transfer;
mod two_factor; // feature:two_factor
mod types;
mod user_data;
mod view_links;
mod webhooks; // feature:webhooks
