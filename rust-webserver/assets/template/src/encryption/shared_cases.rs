//! The values in `testdata/crypto_cases.json`.

use super::*;

/// The values every template must agree on (spec 07-crypto.md). The same
/// file is in the Go and Python templates.
fn cases() -> serde_json::Value {
    serde_json::from_str( include_str!( "../testdata/crypto_cases.json" ) ).unwrap()
}

fn each( cases: &serde_json::Value , name: &str , check: impl Fn( &dyn Fn( &str ) -> String ) ) {
    let list = cases[ name ].as_array().unwrap();
    assert!( !list.is_empty() , "{name}" );
    for case in list {
        check( &|field| case[ field ].as_str().unwrap().to_string() );
    }
}

#[test]
fn the_shared_cases_agree() {
    let cases = cases();
    each( &cases , "subkeys" , |case| {
        let subkey = Key::parse( &case( "key" ) ).map( |key| key.subkey( &case( "purpose" ) ).to_hex() );
        assert_eq!( subkey.unwrap_or_default() , case( "subkey" ) , "{}" , case( "purpose" ) );
    } );
    each( &cases , "fingerprints" , |case| {
        assert_eq!( Key::parse( &case( "key" ) ).unwrap().fingerprint() , case( "fingerprint" ) );
    } );
    let open = |case: &dyn Fn( &str ) -> String| {
        let key = Key::parse( &case( "key" ) ).map_err( |_| Tampered )?;
        key.open( &from_base64url( &case( "sealed" ) ).ok_or( Tampered )? , case( "bound" ).as_bytes() )
    };
    each( &cases , "opens" , |case| {
        assert_eq!( open( case ).as_deref() , Ok( case( "plain" ).as_bytes() ) , "{}" , case( "name" ) );
    } );
    each( &cases , "refused" , |case| {
        assert_eq!( open( case ) , Err( Tampered ) , "{}" , case( "name" ) );
    } );
}

// >>> feature:two_factor
#[test]
fn the_shared_two_factor_cases_agree() {
    let cases = cases();
    for case in cases[ "totp" ].as_array().unwrap() {
        let step = case[ "seconds" ].as_i64().unwrap() / 30;
        assert_eq!( totp_code( case[ "secret" ].as_str().unwrap() , step ).as_deref() , case[ "code" ].as_str() );
    }
    each( &cases , "recovery_codes" , |case| {
        assert_eq!( hash_recovery_code( &case( "typed" ) ) , case( "sha256" ) );
    } );
}
// <<< feature:two_factor
