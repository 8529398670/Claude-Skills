//! The switches (OVR-10): a feature that is part of the app and switched off
//! answers as if it were not there.

use crate::config::Config;
use crate::errors::{ Result , not_found };
use crate::http::Ctx;
use crate::instances::Overrides;

/// Whether a feature is on for a request in an instance with these overrides.
/// One without a switch always is.
pub fn is_on( feature: &str , config: &Config , overrides: &Overrides ) -> bool {
    match feature {
        "api_keys" => config.auth.api_keys && !overrides.api_keys_off,
        "mcp" => config.server.mcp && is_on( "api_keys" , config , overrides ), // feature:mcp
        "files" => config.files.enabled,                                    // feature:files
        "webhooks" => config.webhooks.enabled,                              // feature:webhooks
        "metrics" => config.metrics.enabled && is_on( "api_keys" , config , overrides ), // feature:metrics
        "logs" => config.logs.enabled,                                      // feature:logs
        "two_factor" => config.auth.two_factor,                             // feature:two_factor
        "passwords" => config.auth.passwords && !overrides.passwords_off,   // feature:passwords
        "invite_links" => config.auth.invite_links && !overrides.invite_links_off, // feature:invite_links
        _ => true,
    }
}

pub fn require( c: &Ctx , feature: &str ) -> Result<()> {
    if is_on( feature , &c.config() , &c.overrides() ) {
        return Ok( () );
    }
    let message =
        if feature == "api_keys" { "api keys are disabled on this server" } else { "not found" };
    Err( not_found( message ).into() )
}
