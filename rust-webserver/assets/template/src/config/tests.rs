use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::edit::{ Edit , apply };
use super::layout::{ clean , docker_address , project_dir_of , server_address };
use super::schema::Apply;
use super::*;

#[test]
fn the_embedded_defaults_load_validate_and_name_the_project() {
    let text = defaults_text();
    assert!( !text.contains( "{{" ) , "a placeholder was left in" );
    let decoded = decode( "" ).unwrap();
    assert_eq!( decoded.config , Config::defaults() );
    assert!( decoded.in_file.is_empty() );
    assert_eq!( decoded.config.app.name , name() );
    assert_eq!( decoded.config.server.cookie_name , format!( "{}_session" , slug() ) );
    // The file written by `config init` sets every key itself and changes nothing.
    let whole = decode( text ).unwrap();
    assert_eq!( whole.config , decoded.config );
    assert_eq!( whole.in_file.len() , Config::KEYS.len() );
}

#[test]
fn defaults_and_the_code_know_the_same_keys() {
    let from_file: BTreeSet<( String , KeyType )> =
        Schema::embedded().keys().map( |key| ( key.path.clone() , key.kind ) ).collect();
    let from_code: BTreeSet<( String , KeyType )> =
        Config::KEYS.iter().map( |( path , kind )| ( path.to_string() , *kind ) ).collect();
    let only_in_file: Vec<_> = from_file.difference( &from_code ).collect();
    let only_in_code: Vec<_> = from_code.difference( &from_file ).collect();
    assert!( only_in_file.is_empty() , "defaults.yaml has keys the code lacks: {only_in_file:?}" );
    assert!( only_in_code.is_empty() , "the code has keys defaults.yaml lacks: {only_in_code:?}" );
}

#[test]
fn every_key_carries_an_apply_tag() {
    let untagged: Vec<_> =
        Schema::embedded().keys().filter( |key| !key.tagged ).map( |key| &key.path ).collect();
    assert!( untagged.is_empty() , "tag these in defaults.yaml: {untagged:?}" );
}

#[test]
fn every_key_has_help() {
    let bare: Vec<_> =
        Schema::embedded().keys().filter( |key| key.help.is_empty() ).map( |key| &key.path ).collect();
    assert!( bare.is_empty() , "no help for {bare:?}" );
}

#[test]
fn a_key_that_names_a_path_is_file_only() {
    for key in Schema::embedded().keys() {
        let looks_like_a_path = key.name.ends_with( "_dir" ) || key.name.ends_with( "_file" );
        assert_eq!(
            key.file_only(),
            looks_like_a_path,
            "{}: add it to schema::FILE_ONLY if it names a path (CFG-33)",
            key.path
        );
    }
}

#[test]
fn tags_follow_the_template() {
    let schema = Schema::embedded();
    let apply = |path: &str| schema.key( path ).unwrap().apply;
    assert_eq!( apply( "server.port" ) , Apply::Restart );
    assert_eq!( apply( "server.public_url" ) , Apply::Live );
    assert_eq!( apply( "server.rate_limit_max" ) , Apply::Live );
    assert_eq!( apply( "server.body_limit_bytes" ) , Apply::Restart );
    assert_eq!( apply( "logs.retention_days" ) , Apply::Live );
    assert_eq!( apply( "logs.enabled" ) , Apply::Restart );
    assert_eq!( apply( "docker.memory" ) , Apply::Scripts );
    assert_eq!( apply( "build.targets" ) , Apply::Scripts );
    assert_eq!( apply( "instances.max_open" ) , Apply::Restart );
    assert_eq!( apply( "app.name" ) , Apply::Restart );
}

#[test]
fn types_and_defaults_come_from_the_file() {
    let schema = Schema::embedded();
    assert_eq!( schema.key( "server.port" ).unwrap().default , SettingValue::Int( default_port() ) );
    assert_eq!( schema.key( "docker.cpus" ).unwrap().default , SettingValue::Text( "1".into() ) );
    assert_eq!(
        schema.key( "server.trusted_proxies" ).unwrap().default,
        SettingValue::List( vec![ "172.17.0.1".into() , "127.0.0.1".into() , "::1".into() ] )
    );
    assert_eq!( schema.key( "transfer.max_bytes" ).unwrap().default , SettingValue::Int( 2_147_483_648 ) );
}

#[test]
fn an_empty_value_keeps_the_default_and_an_empty_list_is_empty() {
    let decoded =
        decode( "server:\n  port:\n  host:\n  trust_proxy: false\n  trusted_proxies:\nauth:\n" )
            .unwrap();
    assert_eq!( decoded.config.server.port , default_port() );
    assert_eq!( decoded.config.server.host , "127.0.0.1" );
    assert!( decoded.config.server.trusted_proxies.is_empty() );
    assert!( !decoded.in_file.contains( "server.port" ) );
    assert!( decoded.in_file.contains( "server.trusted_proxies" ) );
}

#[test]
fn a_number_is_text_where_text_is_wanted() {
    let decoded = decode( "docker:\n  cpus: 2\n  memory: 512m\n" ).unwrap();
    assert_eq!( decoded.config.docker.cpus , "2" );
}

#[test]
fn decoding_is_strict_and_each_message_starts_with_its_key() {
    for ( text , start ) in [
        ( "serverr:\n  port: 1\n" , "serverr: unknown section" ),
        ( "server:\n  prot: 1\n" , "server.prot: unknown key" ),
        ( "server:\n  port: yes\n" , "server.port: expected a whole number" ),
        ( "server:\n  port: 1.5\n" , "server.port: expected a whole number" ),
        ( "server:\n  secure_cookies: 1\n" , "server.secure_cookies: expected true or false" ),
        ( "server:\n  secure_cookies: \"true\"\n" , "server.secure_cookies: expected true or false" ),
        ( "server:\n  host: [a]\n" , "server.host: expected a single value, found a list" ),
        ( "server:\n  host: {a: b}\n" , "server.host: expected a single value, found a mapping" ),
        ( "server:\n  trusted_proxies: 127.0.0.1\n" , "server.trusted_proxies: expected a list" ),
        (
            "server:\n  trusted_proxies: [[a]]\n",
            "server.trusted_proxies: a list holds only single values",
        ),
        ( "server: 5\n" , "server: expected a mapping of keys" ),
    ] {
        let problems = decode( text ).unwrap_err();
        assert!(
            problems.iter().any( |problem| problem.starts_with( start ) ),
            "{text:?} gave {problems:?}"
        );
    }
    assert!(
        decode( "server:\n  port: 1\n  port: 2\n" ).unwrap_err()[ 0 ].contains( "duplicate key `port`" )
    );
    assert!(
        decode( "server:\n  port: 1\nserver:\n  host: x\n" ).unwrap_err()[ 0 ]
            .contains( "duplicate key `server`" )
    );
    assert!( decode( "- a\n- b\n" ).is_err() );
    assert!( decode( "server: [\n" ).is_err() );
}

#[test]
fn the_legacy_secret_key_is_an_unknown_key() {
    let problems = decode( "server:\n  secret_key: abc\n" ).unwrap_err();
    assert!( problems[ 0 ].starts_with( "server.secret_key: unknown key" ) );
}

#[test]
fn validation_reports_every_problem_at_once() {
    let problems = decode(
        "server:\n  port: 0\n  public_url: example.com\n  trusted_proxies: [10.0.0.0/4]\n  live_reload: sometimes\n\
         auth:\n  session_ttl_seconds: 100\n  session_max_age_seconds: 50\n\
         logs:\n  retention_days: 0\n  max_total_mb: 10\n  max_file_mb: 20\n\
         docker:\n  image: Bad Name\n  restart: sometimes\napp:\n  name: \"  \"\n  accent: red\n",
    )
    .unwrap_err();
    for key in [
        "server.port",
        "server.public_url",
        "server.trusted_proxies",
        "server.live_reload",
        "auth.session_max_age_seconds",
        "logs.retention_days",
        "logs.max_file_mb",
        "docker.image",
        "docker.restart",
        "app.name",
        "app.accent",
    ] {
        assert!(
            problems.iter().any( |problem| problem.starts_with( &format!( "{key} " ) ) ),
            "{key} in {problems:?}"
        );
    }
}

#[test]
fn trust_proxy_needs_something_to_trust_and_files_need_room_for_a_piece() {
    let problems = decode( "server:\n  trust_proxy: true\n  trusted_proxies: []\n" ).unwrap_err();
    assert!( problems[ 0 ].starts_with( "server.trusted_proxies " ) );
    let problems = decode( "server:\n  body_limit_bytes: 1000\n" ).unwrap_err();
    assert!( problems[ 0 ].starts_with( "server.body_limit_bytes " ) && problems[ 0 ].contains( "786432" ) );
    assert!( decode( "server:\n  body_limit_bytes: 1000\nfiles:\n  enabled: false\n" ).is_ok() );
}

#[test]
fn placeholders_are_replaced_only_when_present() {
    assert_eq!(
        fill_placeholders( "a {{PROJECT_NAME}} b {{PROJECT_SLUG}}" ),
        format!( "a {} b {}" , name() , slug() )
    );
    assert_eq!( fill_placeholders( "nothing" ) , "nothing" );
}

#[test]
fn example_is_the_header_and_the_defaults_byte_for_byte() {
    let text = example_text();
    assert!( text.ends_with( defaults_text() ) );
    assert!( text.starts_with( "# =====" ) );
    assert!( !text.contains( "{{" ) );
}

#[test]
fn relative_paths_resolve_against_the_project_dir() {
    assert_eq!( project_dir_of( Path::new( "/p/config/config.yaml" ) ) , Path::new( "/p" ) );
    assert_eq!(
        project_dir_of( Path::new( "/home/u/.config/app/config.yaml" ) ),
        Path::new( "/home/u/.config/app" )
    );
    assert_eq!( clean( Path::new( "/p/./static" ) ) , Path::new( "/p/static" ) );
    assert_eq!( clean( Path::new( "/p/a/../b" ) ) , Path::new( "/p/b" ) );

    let location = Location::of( "/p/config/config.yaml".into() );
    let mut config = Config::defaults();
    config.server.app_dir = "./data/app".into();
    config.server.language_file = "texts/language.yaml".into();
    let layout = Layout::resolve( &location , &config );
    assert_eq!( layout.static_dir , Path::new( "/p/static" ) );
    assert_eq!( layout.app_dir , Path::new( "/p/data/app" ) );
    assert_eq!( layout.language_file , Path::new( "/p/texts/language.yaml" ) );
    assert_eq!( layout.control_database() , Path::new( "/p/data/app/control.db" ) );
    config.server.app_dir = "/elsewhere".into();
    assert_eq!( Layout::resolve( &location , &config ).app_dir , Path::new( "/elsewhere" ) );
}

#[test]
fn default_app_dir_is_under_the_home_config_folder() {
    let location = Location::of( "/p/config/config.yaml".into() );
    let layout = Layout::resolve( &location , &Config::defaults() );
    assert_eq!( layout.app_dir , layout::home_config_dir() );
    assert!(
        layout.app_dir.ends_with( slug() ) || layout.app_dir.ends_with( format!( "{}-data" , slug() ) )
    );
}

#[test]
fn the_language_file_is_the_first_that_exists() {
    let folder = tempfile::tempdir().unwrap();
    let location = Location::of( folder.path().join( "config" ).join( "config.yaml" ) );
    let mut config = Config::defaults();
    config.server.app_dir = folder.path().join( "data" ).display().to_string();
    // Nothing on disk: the one beside config.yaml.
    let layout = Layout::resolve( &location , &config );
    assert_eq!( layout.language_file , folder.path().join( "config" ).join( "language.yaml" ) );
    assert!( !layout.language_on_disk() );
    // Then the app dir's.
    std::fs::create_dir_all( folder.path().join( "data" ) ).unwrap();
    std::fs::write( folder.path().join( "data" ).join( "language.yaml" ) , "x" ).unwrap();
    let layout = Layout::resolve( &location , &config );
    assert_eq!( layout.language_file , folder.path().join( "data" ).join( "language.yaml" ) );
    assert!( layout.language_on_disk() );
    // Then the one the file names.
    config.server.language_file = "mine.yaml".into();
    let layout = Layout::resolve( &location , &config );
    assert_eq!( layout.language_file , folder.path().join( "mine.yaml" ) );
    assert!( !layout.language_on_disk() );
}

#[test]
fn the_app_dir_holds_what_the_spec_lists() {
    let location = Location::of( "/p/config/config.yaml".into() );
    let mut config = Config::defaults();
    config.server.app_dir = "/state".into();
    let layout = Layout::resolve( &location , &config );
    assert_eq!( layout.storage_dir() , Path::new( "/state/storage" ) );
    assert_eq!( layout.files_dir() , Path::new( "/state/storage/files" ) );
    assert_eq!( layout.uploads_dir() , Path::new( "/state/uploads" ) );
    assert_eq!( layout.logs_dir() , Path::new( "/state/logs" ) );
    assert_eq!( layout.backups_dir() , Path::new( "/state/backups" ) );
    assert_eq!( layout.config_backup() , Path::new( "/state/config.yaml.bak" ) );
    assert_eq!( layout.rotate_dir() , Path::new( "/state/.rotate" ) );
    assert_eq!( layout.control_socket() , Path::new( "/state/control.sock" ) );
}

#[cfg( unix )]
#[test]
fn creating_the_app_dir_makes_private_folders() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let location = Location::of( folder.path().join( "config" ).join( "config.yaml" ) );
    let mut config = Config::defaults();
    config.server.app_dir = folder.path().join( "state" ).display().to_string();
    let layout = Layout::resolve( &location , &config );
    layout.create_dirs().unwrap();
    for dir in [ layout.app_dir.clone() , layout.storage_dir() , layout.logs_dir() ] {
        assert_eq!( std::fs::metadata( dir ).unwrap().permissions().mode() & 0o777 , 0o700 );
    }
}

#[test]
fn the_link_address_names_its_source() {
    let mut config = Config::defaults();
    config.server.port = 8080;
    config.docker.host_port = 8080;
    let local = server_address( &config );
    assert_eq!( local.url , "http://127.0.0.1:8080" );
    assert!( local.source.starts_with( "server.host and server.port" ) );

    config.server.host = "0.0.0.0".into();
    assert_eq!( server_address( &config ).url , "http://127.0.0.1:8080" );
    config.server.host = "::".into();
    assert_eq!( server_address( &config ).url , "http://[::1]:8080" );
    config.server.host = "::1".into();
    assert_eq!( server_address( &config ).url , "http://[::1]:8080" );
    config.server.host = "".into();
    assert_eq!( server_address( &config ).url , "http://127.0.0.1:8080" );

    assert_eq!( docker_address( &config ).url , "http://127.0.0.1:8080" );
    assert!( docker_address( &config ).source.starts_with( "docker.bind_address and docker.host_port" ) );

    config.server.public_url = "https://app.example.com/".into();
    let public = server_address( &config );
    assert_eq!(
        ( public.url.as_str() , public.source.as_str() ),
        ( "https://app.example.com" , "server.public_url" )
    );
    assert_eq!( docker_address( &config ) , public );
}

#[test]
fn a_config_file_is_created_from_the_defaults_once() {
    let folder = tempfile::tempdir().unwrap();
    let location = Location::of( folder.path().join( "home" ).join( "config.yaml" ) );
    assert!( !location.exists );
    layout::create_config( &location ).unwrap();
    assert_eq!( std::fs::read_to_string( &location.config_file ).unwrap() , defaults_text() );
    assert!( layout::create_config( &location ).unwrap_err().to_string().contains( "already exists" ) );
    #[cfg( unix )]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata( &location.config_file ).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn a_pending_rotation_is_noticed() {
    let folder = tempfile::tempdir().unwrap();
    let location = Location::of( folder.path().join( "config" ).join( "config.yaml" ) );
    let mut config = Config::defaults();
    config.server.app_dir = folder.path().display().to_string();
    let layout = Layout::resolve( &location , &config );
    assert!( !layout.rotation_pending() );
    std::fs::create_dir_all( layout.rotate_dir() ).unwrap();
    std::fs::write( layout.rotate_dir().join( "control.db" ) , "x" ).unwrap();
    assert!( !layout.rotation_pending() , "staging alone was never committed" );
    std::fs::write( layout.rotation_marker() , "x" ).unwrap();
    assert!( layout.rotation_pending() );
}

fn value_of( json: &Value ) -> SettingValue {
    match json {
        Value::Bool( value ) => SettingValue::Bool( *value ),
        Value::Number( number ) => SettingValue::Int( number.as_i64().expect( "a whole number" ) ),
        Value::String( text ) => SettingValue::Text( text.clone() ),
        Value::Array( items ) => SettingValue::List(
            items.iter().map( |item| item.as_str().expect( "text" ).to_string() ).collect(),
        ),
        other => panic!( "not a setting: {other}" ),
    }
}

#[test]
fn every_shared_case_gives_the_same_output() {
    let cases: Vec<Value> =
        serde_json::from_str( include_str!( "testdata/yaml_edit_cases.json" ) ).unwrap();
    assert_eq!( cases.len() , 36 , "the shared file changed: update this test" );
    for case in cases {
        let name = case[ "name" ].as_str().unwrap();
        let input = case[ "input" ].as_str().unwrap();
        let edits: Vec<Edit> = case[ "edits" ]
            .as_array()
            .map( |edits| {
                edits
                    .iter()
                    .map( |edit| Edit {
                        path: edit[ "path" ].as_str().unwrap().to_string(),
                        value: value_of( &edit[ "value" ] ),
                    } )
                    .collect()
            } )
            .unwrap_or_default();
        let deletes: Vec<&str> = case[ "deletes" ]
            .as_array()
            .map( |deletes| deletes.iter().map( |path| path.as_str().unwrap() ).collect() )
            .unwrap_or_default();
        let result = apply( input , &edits , &deletes , &|_| None );
        if case[ "error" ].as_bool() == Some( true ) {
            let err = result.expect_err( name );
            assert!( err.to_string().ends_with( "edit it by hand" ) , "{name}: {err}" );
        } else {
            assert_eq!( result.expect( name ) , case[ "output" ].as_str().unwrap() , "{name}" );
        }
    }
}
