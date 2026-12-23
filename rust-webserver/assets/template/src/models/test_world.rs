//! Test helpers every model's tests share: a database and an app directory per
//! test, accounts, and (with files) uploads.

use tempfile::TempDir;

use super::user_data::Places;
use super::{ By , Role , User };
use crate::db::{ Options , Store , USERS };
use crate::encryption::Key;
// >>> feature:files
use super::files;
// <<< feature:files

/// A database and an app directory that last one test.
pub( crate ) struct World {
    _dir: TempDir,
    pub store: Store,
    pub places: Places,
}

impl World {
    pub fn new() -> World {
        let dir = tempfile::tempdir().expect( "a temp dir" );
        let options = Options { root: Key::random() , encrypt: true , migrations: &[] };
        let store = Store::open( &dir.path().join( "app.db" ) , &options ).expect( "a store" );
        let places = Places::new( dir.path() );
        World { _dir: dir , store , places }
    }

    pub fn user( &self , name: &str , role: Role ) -> User {
        self.store
            .write( |tx| {
                let user = User {
                    id: tx.next_id( USERS )?,
                    display_name: name.to_string(),
                    role,
                    created_at: Some( crate::time::Time::now() ),
                    ..User::default()
                };
                tx.put( USERS , user.id , &user )?;
                Ok( user )
            } )
            .expect( "a user" )
    }

    pub fn by( &self , user: &User ) -> By {
        By::Account { id: user.id , key: String::new() }
    }

    // >>> feature:files
    /// A whole file made the way a client makes one.
    pub fn upload( &self , user: &User , name: &str , bytes: &[ u8 ] ) -> files::File {
        let settings = files::Settings::default();
        let started = self
            .store
            .write( |tx| {
                files::start( tx , &settings , user.id , name , bytes.len() as u64 , "text/plain" )
            } )
            .expect( "start" );
        for ( index , piece ) in bytes.chunks( files::CHUNK_BYTES as usize ).enumerate() {
            files::write_piece(
                &self.store,
                &self.places.files,
                user.id,
                &started.id,
                index as u64,
                piece,
            )
            .expect( "a piece" );
        }
        files::finish( &self.store , &self.places.files , &self.by( user ) , &started.id ).expect( "finish" )
    }

    pub fn download( &self , user: &User , id: &str ) -> Vec<u8> {
        let mut download = files::open_download(
            &self.store,
            &self.places.files,
            files::Scope::Owner( user.id ),
            id,
        )
        .expect( "open" );
        let mut bytes = Vec::new();
        std::io::Read::read_to_end( &mut download.reader , &mut bytes ).expect( "read" );
        bytes
    }

    pub fn names_of( &self , user: &User ) -> Vec<String> {
        let mut names: Vec<String> = self
            .store
            .read( |tx| files::ready_files( tx , user.id ) )
            .expect( "files" )
            .into_iter()
            .map( |file| file.name )
            .collect();
        names.sort();
        names
    }
    // <<< feature:files
}

pub( crate ) fn sample( length: usize ) -> Vec<u8> {
    ( 0..length ).map( |at| ( at % 251 ) as u8 ).collect()
}
