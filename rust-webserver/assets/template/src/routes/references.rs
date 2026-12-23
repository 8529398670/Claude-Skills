use crate::errors::{ Result , not_found }; // feature:openapi|mcp
use crate::http::{ Ctx , Response }; // feature:openapi|mcp
use crate::mcp; // feature:mcp
use macros::route; // feature:openapi|mcp

// >>> feature:openapi|mcp
/// A generated reference, embedded when the app was built (HTTP-26): 404 when
/// there is none.
fn sent( body: &'static str , kind: &str ) -> Result<Response> {
    if body.is_empty() {
        return Err( not_found( "not found" ).into() );
    }
    Ok( Response::bytes( 200 , kind , body ) )
}
// <<< feature:openapi|mcp

// >>> feature:openapi
#[route(
    "GET /api/api.json",
    summary = "This document",
    tag = "Monitoring",
    feature = "openapi",
    reply_type = "application/json",
    mcp_http = "The API reference itself; GET /api/mcp.json is the MCP one.",  // feature:mcp
)]
fn get_open_api( _c: &Ctx ) -> Result<Response> {
    sent( include_str!( "../../config/api.json" ) , "application/json; charset=utf-8" )
}
// <<< feature:openapi

// >>> feature:openapi
#[route(
    "GET /api/api.md",
    summary = "The API reference as Markdown tables for people",
    tag = "Monitoring",
    feature = "openapi",
    reply_type = "text/markdown",
    mcp_http = "The API reference itself, for people; GET /api/api.json is the same as JSON.",  // feature:mcp
)]
fn get_api_doc( _c: &Ctx ) -> Result<Response> {
    sent( include_str!( "../../config/api.md" ) , "text/markdown; charset=utf-8" )
}
// <<< feature:openapi

// >>> feature:mcp
#[route(
    "GET /api/mcp.json",
    summary = "The MCP tools: every tool /mcp has, its arguments, and the route it stands for",
    tag = "Monitoring",
    feature = "mcp",
    reply_type = "application/json",
    mcp_http = "The MCP reference itself; tools/list gives the same list.",  // feature:mcp
)]
fn get_mcp_manifest( _c: &Ctx ) -> Result<Response> {
    sent( include_str!( "../../config/mcp.json" ) , "application/json; charset=utf-8" )
}
// <<< feature:mcp

// >>> feature:mcp
#[route(
    "GET /api/mcp.md",
    summary = "The MCP tools as Markdown tables for people",
    tag = "Monitoring",
    feature = "mcp",
    reply_type = "text/markdown",
    mcp_http = "The MCP reference itself, for people; tools/list gives the same list.",  // feature:mcp
)]
fn get_mcp_doc( _c: &Ctx ) -> Result<Response> {
    sent( include_str!( "../../config/mcp.md" ) , "text/markdown; charset=utf-8" )
}
// <<< feature:mcp

// >>> feature:mcp
#[route(
    "DELETE /mcp",
    summary = "Refused: this server keeps no sessions",
    tag = "Monitoring",
    access = PUBLIC,
    feature = "mcp",
    status = 405,
)]
fn mcp_session( c: &Ctx ) -> Result<()> {
    mcp::method_not_allowed( c );
    Ok( () )
}
// <<< feature:mcp

// >>> feature:mcp
#[route(
    "GET /mcp",
    summary = "Refused: this server has no stream",
    tag = "Monitoring",
    access = PUBLIC,
    feature = "mcp",
    status = 405,
)]
fn mcp_stream( c: &Ctx ) -> Result<()> {
    mcp::method_not_allowed( c );
    Ok( () )
}
// <<< feature:mcp

// >>> feature:mcp
#[route(
    "POST /mcp",
    summary = "Model Context Protocol, at the key's role",
    tag = "Monitoring",
    access = KEY_ONLY,
    feature = "mcp",
    raw_body = "A JSON-RPC 2.0 request.",
    reply_type = "application/json",
    mcp_http = "The MCP endpoint itself.",  // feature:mcp
)]
fn serve_mcp( c: &Ctx ) -> Result<Response> {
    mcp::serve( c )
}
// <<< feature:mcp
