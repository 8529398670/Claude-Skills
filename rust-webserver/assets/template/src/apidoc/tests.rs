use std::collections::BTreeMap;

use macros::schema;
use serde_json::{ Map , Value , json };

use super::*;
use crate::time::Time;

#[schema( name = "Pet" , doc = "An animal." )]
struct Pet {
    /// What it answers to.
    name: String,
    #[field( omit )]
    born: Option<Time>,
    owner: Option<u64>,
    kind: Kind,
}

#[schema]
enum Kind {
    HouseCat,
    Dog,
}

#[schema]
struct Page {
    /// Rows to return.
    #[field( query , minimum = 1 , maximum = 1000 , default = 200 )]
    limit: u32,
}

#[schema]
struct Request {
    #[field( path = "pet_id" )]
    id: u64,
    #[field( flatten )]
    page: Page,
    #[field( min_length = 1 , max_length = 5 , error = "name must be 1-5 characters" )]
    name: String,
    #[field( omit , one_of = [ "asc" , "desc" ] )]
    dir: Option<String>,
    #[field( omit , nullable )]
    expect: Option<String>,
    #[field( omit )]
    tags: BTreeMap<String , String>,
}

fn decode( values: Value ) -> Result<Request , String> {
    let Value::Object( values ) = values else { panic!() };
    Input::of::<Request>().decode( values , false ).map_err( |fault| fault.message )
}

#[test]
fn types_become_schemas() {
    let mut builder = Builder::default();
    assert_eq!( Pet::schema( &mut builder ) , json!( { "$ref": "#/components/schemas/Pet" } ) );
    assert_eq!(
        builder.components[ "Pet" ],
        json!( {
            "type": "object",
            "description": "An animal.",
            "required": [ "kind" , "name" , "owner" ],
            "properties": {
                "name": { "type": "string" , "description": "What it answers to." },
                "born": { "type": "string" , "format": "date-time" },
                "owner": { "type": [ "integer" , "null" ] },
                "kind": { "type": "string" , "enum": [ "house_cat" , "dog" ] },
            },
        } )
    );
    assert_eq!(
        nullable( describe( Pet::schema( &mut builder ) , "Yours." ) ),
        json!( {
            "oneOf": [ { "$ref": "#/components/schemas/Pet" } , { "type": "null" } ],
            "description": "Yours.",
        } )
    );
}

#[test]
fn a_sound_request_is_read() {
    let request = decode( json!( { "id": 3 , "name": "rex" , "expect": null } ) ).unwrap();
    assert_eq!( ( request.id , request.page.limit ) , ( 3 , 200 ) );
    assert_eq!( request.expect , None );
    assert!( request.tags.is_empty() );
}

#[test]
fn a_faulty_request_says_what_is_wrong() {
    let refused = |values| decode( values ).unwrap_err();
    assert_eq!( refused( json!( { "id": 1 , "name": "rex" , "zoo": 1 , "ant": 1 } ) ) , "unknown field: ant" );
    assert_eq!( refused( json!( { "id": 1 } ) ) , "name must be 1-5 characters" );
    assert_eq!( refused( json!( { "id": 1 , "name": "toolong" } ) ) , "name must be 1-5 characters" );
    assert_eq!( refused( json!( { "id": 1 , "name": 7 } ) ) , "malformed request body" );
    assert_eq!( refused( json!( { "id": "x" , "name": "rex" } ) ) , "id is invalid" );
    assert_eq!( refused( json!( { "id": 1 , "name": "rex" , "limit": 0 } ) ) , "limit is invalid" );
    assert_eq!(
        refused( json!( { "id": 1 , "name": "rex" , "dir": "up" } ) ),
        "dir must be one of: asc, desc"
    );
    assert_eq!( refused( json!( { "id": 1 , "name": "rex" , "dir": null } ) ) , "malformed request body" );
}

#[test]
fn url_fields_are_read_as_their_type() {
    let input = Input::of::<Request>();
    let mut values = Map::new();
    let path = |name: &str| ( name == "pet_id" ).then_some( "7" );
    input.read_url( &mut values , path , |name| ( name == "limit" ).then_some( "5" ) ).unwrap();
    assert_eq!( Value::Object( values ) , json!( { "id": 7 , "limit": 5 } ) );
    let fault = input.read_url( &mut Map::new() , |_| Some( "x" ) , |_| None ).unwrap_err();
    assert_eq!( ( fault.message.as_str() , fault.field.as_deref() ) , ( "id is invalid" , Some( "id" ) ) );
}

#[test]
fn bulk_items_win_over_what_they_share() {
    let bulk = |values: Value| {
        let Value::Object( values ) = values else { panic!() };
        bulk_input( Input::of::<Request>() , values ).map_err( |fault| fault.message )
    };
    let items =
        bulk( json!( { "items": [ { "id": 1 } , { "id": 2 , "name": "b" } ] , "shared": { "name": "a" } } ) );
    let names: Vec<_> = items.unwrap().iter().map( |item| item[ "name" ].clone() ).collect();
    assert_eq!( names , [ "a" , "b" ] );
    assert_eq!( bulk( json!( {} ) ).unwrap_err() , "items is required" );
    assert_eq!( bulk( json!( { "items": [] } ) ).unwrap_err() , "items must hold 1 to 100 entries" );
    assert_eq!( bulk( json!( { "items": [ 1 ] } ) ).unwrap_err() , "malformed request body" );
    assert_eq!( bulk( json!( { "items": [] , "x": 1 } ) ).unwrap_err() , "unknown field: x" );
    assert_eq!(
        bulk( json!( { "items": [ {} ] , "shared": { "id": 1 } } ) ).unwrap_err(),
        "unknown field: shared.id"
    );
}

#[test]
fn bulk_twin_drops_the_parameters() {
    let op = Op { path: "/api/files/{file_id}/delete" , bulk: true , ..Op::NEW };
    assert_eq!( op.bulk_twin().unwrap() , "/api/bulk/files/delete" );
}
