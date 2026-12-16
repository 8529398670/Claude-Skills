package routes

import (
	sha256 "crypto/sha256"
	hex "encoding/hex"
	json "encoding/json"
	fs "io/fs"
	io "io"
	http "net/http"
	os "os"
	filepath "path/filepath"
	regexp "regexp"
	sort "sort"
	strconv "strconv"
	strings "strings"
	testing "testing"
	fstest "testing/fstest"
	time "time"

	fiber "github.com/gofiber/fiber/v3"

	config "{{MODULE_PATH}}/server/config"
	db "{{MODULE_PATH}}/server/db"
	encryption "{{MODULE_PATH}}/server/encryption"
	instances "{{MODULE_PATH}}/server/instances"
	jobs "{{MODULE_PATH}}/server/jobs" // feature:jobs|metrics
	language "{{MODULE_PATH}}/server/language"
	logs "{{MODULE_PATH}}/server/logs" // feature:logs
	metrics "{{MODULE_PATH}}/server/metrics" // feature:metrics
	models "{{MODULE_PATH}}/server/models"
	security "{{MODULE_PATH}}/server/security"
	static "{{MODULE_PATH}}/server/static"
	stream "{{MODULE_PATH}}/server/stream" // feature:logs
	webhooks "{{MODULE_PATH}}/server/webhooks" // feature:webhooks
)

// The isolation walk (spec 14-instances.md, conformance "Instances:
// isolation walk"). Instance B holds a canary in every kind of record it
// can. Every documented route, and every tool in config/mcp.json, is
// called with each of instance A's credentials -- the seat, an instance
// admin, an admin, a user, and a key -- with ids 1 to 3 and each of B's own
// record ids in every id slot, and a header naming B on every request. Then:
//
//   - no answer to A ever holds a B canary, B's id, or one of B's record ids
//     it was not handed;
//   - no id of B's in a path is ever acted on (2xx);
//   - B's database and files are byte for byte what they were;
//   - a credential of A's relabelled with B's id signs in nowhere.
//
// A new route or tool is walked the moment it is declared or in mcp.json.

// walkSkipped are the routes the walk does not call, each for a reason.
var walkSkipped = map[string]string{
	"GET /api/owner/logs/stream":   "a stream that never ends; TestAnInstanceAdminReadsOnlyTheirOwnLog covers its scope",
	"GET /mcp":                     "the MCP stream; tools are walked through POST /mcp below",
	"DELETE /mcp":                  "ends an MCP session, which holds no instance data",
	"POST /mcp":                    "walked tool by tool below",
	"GET /api/owner/settings":      "reads config.yaml through the defaults main.go registers; it holds no instance data",
	"POST /api/owner/settings":     "rewrites config.yaml, which is the container's and holds no instance data",
	"POST /api/owner/jobs/{name}/run": "starts the container's jobs, which visit every instance by design (INST-9)",
}

type walkCredential struct {
	label   string
	role    string
	user_id uint64
	cookie  string
	csrf    string
	key     string // feature:api_keys
}

type walkFixture struct {
	*authFixture
	other       instances.Instance
	other_store *db.Store
	canary      string
	// other_ids are B's own record ids: none may ever reach A.
	other_ids []string
	people    []*walkCredential
	values    []string
	dirty     bool
}

func newWalkFixture( t *testing.T ) ( walk *walkFixture ) {
	t.Helper()
	cfg := &config.Config{
		ProjectName:      "Test",
		DatabasePath:     filepath.Join( t.TempDir() , "test.db" ),
		SecretKey:        strings.Repeat( "ab" , 32 ),
		CookieName:       "session",
		APIKeysEnabled:   true, // feature:api_keys
		PortalEnabled:    true, // feature:api_keys
		MCPEnabled:       true, // feature:mcp
		PasswordsEnabled: true, // feature:passwords
		TwoFactorEnabled: true, // feature:two_factor
		InviteLinksEnabled: true, // feature:invite_links
		Webhooks:         config.WebhooksConfig{ Enabled: true }, // feature:webhooks
		Files:            config.FilesConfig{ Enabled: true , MaxFileBytes: 1 << 20 , QuotaBytesPerUser: 1 << 30 }, // feature:files
		SessionTTL:       time.Hour,
	}
	manager , store , owner := testInstance( t , cfg )
	alice , _ := models.CreateUser( store , "Alice" , models.RoleUser )
	static_server , _ := static.New( fstest.MapFS{ "index.html": { Data: []byte( "index" ) } } )
	settings := config.NewStaticHolder( cfg )
	lang , lang_err := language.Parse( readConfig( t , "language.yaml" ) )
	if lang_err != nil { t.Fatal( lang_err ) }
	// Wired as main.go wires it, so every route runs for real.
	handlers := New( manager , settings , security.New( manager , settings ) , lang , static_server , "test" )
	// >>> feature:logs
	logger := logs.New( config.LogsConfig{ Enabled: true , Dir: t.TempDir() , RetentionDays: 7 , MaxTotalBytes: 1 << 20 , MaxFileBytes: 1 << 20 } , cfg.SecretKey , false )
	logger.Scoped( manager.LogScopes() )
	handlers.Logs = logger
	handlers.LogStreams = stream.NewHubs( 2 )
	// <<< feature:logs
	handlers.Jobs = jobs.New( manager.Control() , nil ) // feature:jobs|metrics
	handlers.Webhooks = webhooks.New( manager , settings ) // feature:webhooks
	handlers.Metrics = metrics.New() // feature:metrics
	handlers.ErrorPages = testErrorPages( t ) // feature:maintenance
	// >>> feature:openapi
	handlers.OpenAPI = readConfig( t , "api.json" )
	handlers.APIDoc = readConfig( t , "api.md" )
	// <<< feature:openapi
	// >>> feature:mcp
	handlers.MCPManifest = readConfig( t , "mcp.json" )
	handlers.MCPDoc = readConfig( t , "mcp.md" )
	// <<< feature:mcp
	app := fiber.New()
	app.Use( checkReplies( t ) )
	handlers.Register( app )
	fixture := &authFixture{ app: app , store: store , cfg: cfg , owner: owner , alice: alice , handlers: handlers }

	walk = &walkFixture{ authFixture: fixture }
	walk.other , walk.other_store , walk.canary = secondInstance( t , fixture )
	walk.plantCanaries( t )

	pia := instanceAdmin( t , store , "Pia" )
	adam , err := models.CreateUser( store , "Adam" , models.RoleAdmin )
	if err != nil { t.Fatal( err ) }
	walk.people = []*walkCredential{
		{ label: "seat" , role: models.RoleAdmin , user_id: owner.ID },
		{ label: "instance admin" , role: models.RoleInstanceAdmin , user_id: pia.ID },
		{ label: "admin" , role: models.RoleAdmin , user_id: adam.ID },
		{ label: "user" , role: models.RoleUser , user_id: alice.ID },
	}
	walk.values = append( []string{ "1" , "2" , "3" , walk.other.IID } , walk.other_ids... )
	return
}

// plantCanaries gives B one of everything, each named with the canary.
func ( walk *walkFixture ) plantCanaries( t *testing.T ) {
	t.Helper()
	store := walk.other_store
	users , err := models.ListUsers( store )
	if err != nil { t.Fatal( err ) }
	var holder uint64
	for _ , user := range users {
		if user.DisplayName == walk.canary { holder = user.ID }
	}
	if holder == 0 { t.Fatal( "no canary account in the other instance" ) }
	// >>> feature:api_keys
	_ , key , err := models.IssueAPIKey( store , holder , walk.canary , models.RoleAdmin , time.Hour )
	if err != nil { t.Fatal( err ) }
	walk.other_ids = append( walk.other_ids , key.ID )
	// <<< feature:api_keys
	// >>> feature:invite_links
	_ , link , err := models.IssueInviteLink( store , walk.canary , 5 , time.Hour , holder , "" )
	if err != nil { t.Fatal( err ) }
	walk.other_ids = append( walk.other_ids , link.ID )
	// <<< feature:invite_links
	// >>> feature:webhooks
	_ , hook , err := models.CreateWebhook( store , walk.canary , "https://" + strings.ToLower( walk.canary ) + ".invalid/hook" , []string{ models.EventUserCreated } , holder )
	if err != nil { t.Fatal( err ) }
	walk.other_ids = append( walk.other_ids , hook.ID )
	// <<< feature:webhooks
	// >>> feature:files
	file , err := models.CreateFile( store , walk.cfg , holder , walk.canary + ".txt" , "text/plain" , 4 )
	if err != nil { t.Fatal( err ) }
	walk.other_ids = append( walk.other_ids , file.ID )
	// <<< feature:files
	_ = holder
}

// fingerprint is a digest of an instance's database and files.
func fingerprint( t *testing.T , dir string ) ( digest string ) {
	t.Helper()
	hash := sha256.New()
	for _ , name := range []string{ "app.db" , config.StorageDirName } {
		root := filepath.Join( dir , name )
		filepath.WalkDir( root , func( path string , entry fs.DirEntry , err error ) error {
			if err != nil || entry.IsDir() { return nil }
			body , read_err := os.ReadFile( path )
			if read_err != nil { t.Fatal( read_err ) }
			io.WriteString( hash , path + "\n" )
			hash.Write( body )
			return nil
		} )
	}
	digest = hex.EncodeToString( hash.Sum( nil ) )
	return
}

// ready makes sure each of A's people still exists, at their role, with a
// working session and key. The walk calls routes that delete, demote and
// sign out; it re-checks only after something has changed.
func ( walk *walkFixture ) ready( t *testing.T ) {
	t.Helper()
	if walk.dirty == false && walk.people[ 0 ].cookie != "" { return }
	walk.dirty = false
	for _ , person := range walk.people {
		user , err := models.GetUser( walk.store , person.user_id )
		if err != nil || user.Disabled() || user.Role != person.role {
			replacement , create_err := models.CreateUser( walk.store , person.label , models.RoleUser )
			if create_err != nil { t.Fatal( create_err ) }
			if person.role != models.RoleUser {
				if _ , role_err := models.SetUserRole( walk.store , replacement.ID , 0 , person.role ); role_err != nil { t.Fatal( role_err ) }
			}
			person.user_id , person.cookie , person.key = replacement.ID , "" , "" // feature:api_keys
			person.user_id , person.cookie = replacement.ID , "" // feature:!api_keys
		}
		if person.cookie == "" || walk.status( t , person , false ) != fiber.StatusOK {
			person.cookie = sessionCookie( t , walk.store , walk.cfg , person.user_id )
			person.csrf = ""
		}
		if person.csrf == "" {
			_ , raw := walk.call( t , person , false , http.MethodGet , "/api/me" , nil )
			reply := map[ string ]any{}
			json.Unmarshal( []byte( raw ) , &reply )
			person.csrf , _ = reply[ "csrf_token" ].( string )
		}
		// >>> feature:api_keys
		if person.key == "" || walk.status( t , person , true ) != fiber.StatusOK {
			key_role := person.role
			if key_role == models.RoleInstanceAdmin { key_role = models.RoleAdmin }
			key , _ , err := models.IssueAPIKey( walk.store , person.user_id , "walk" , key_role , time.Hour )
			if err != nil { t.Fatal( err ) }
			person.key = key
		}
		// <<< feature:api_keys
	}
}

func ( walk *walkFixture ) status( t *testing.T , person *walkCredential , with_key bool ) ( status int ) {
	t.Helper()
	status , _ = walk.call( t , person , with_key , http.MethodGet , "/api/me" , nil )
	return
}

// call sends one request as person, by their session or their key, with a
// header naming B: the scope comes from the credential alone (INST-6).
func ( walk *walkFixture ) call( t *testing.T , person *walkCredential , with_key bool , method string , path string , body map[ string ]any ) ( status int , raw string ) {
	t.Helper()
	var reader io.Reader
	if method != http.MethodGet {
		if body == nil { body = map[ string ]any{} }
		if with_key == false { body[ "csrf_token" ] = person.csrf }
		encoded , _ := json.Marshal( body )
		reader = strings.NewReader( string( encoded ) )
	}
	request , _ := http.NewRequest( method , path , reader )
	request.Header.Set( "Content-Type" , "application/json" )
	request.Header.Set( "Accept" , "application/json, text/event-stream" )
	request.Header.Set( "Instance" , walk.other.IID )
	request.Header.Set( "X-Instance" , walk.other.IID )
	if with_key {
		request.Header.Set( "Authorization" , "Bearer " + person.key ) // feature:api_keys
	} else {
		request.Header.Set( "Cookie" , person.cookie )
	}
	response , err := walk.app.Test( request , fiber.TestConfig{ Timeout: 10 * time.Second } )
	if err != nil { t.Fatalf( "%s %s: %v" , method , path , err ) }
	text , _ := io.ReadAll( response.Body )
	status , raw = response.StatusCode , string( text )
	return
}

// check is every assertion about one answer to A.
func ( walk *walkFixture ) check( t *testing.T , what string , sent string , path_value string , status int , raw string ) {
	t.Helper()
	if status >= 500 {
		t.Errorf( "%s: %d %.300s" , what , status , raw )
	}
	if strings.Contains( raw , "CANARY" ) {
		t.Errorf( "%s: B's canary in the answer: %.300s" , what , raw )
	}
	for _ , id := range append( []string{ walk.other.IID } , walk.other_ids... ) {
		if strings.Contains( raw , id ) && strings.Contains( sent , id ) == false {
			t.Errorf( "%s: B's id %s in the answer: %.300s" , what , id , raw )
		}
	}
	if path_value != "" && walk.isOthers( path_value ) && status >= 200 && status < 300 {
		t.Errorf( "%s: acted on B's %s: %d %.300s" , what , path_value , status , raw )
	}
}

func ( walk *walkFixture ) isOthers( value string ) ( result bool ) {
	if value == walk.other.IID { return true }
	for _ , id := range walk.other_ids {
		if value == id { return true }
	}
	return
}

// fill makes a body from a JSON schema's properties, putting value in every
// id-shaped slot.
func fill( schema map[ string ]any , value string ) ( body map[ string ]any ) {
	body = map[ string ]any{}
	properties , _ := schema[ "properties" ].( map[ string ]any )
	number , number_err := strconv.Atoi( value )
	if number_err != nil { number = 1 }
	for name , raw := range properties {
		if name == "csrf_token" { continue }
		property , _ := raw.( map[ string ]any )
		if choices , _ := property[ "enum" ].( []any ); len( choices ) > 0 {
			body[ name ] = choices[ 0 ]
			continue
		}
		kind := schemaType( property )
		switch kind {
		case "integer" , "number":
			body[ name ] = number
		case "boolean":
			body[ name ] = true
		case "array":
			items , _ := property[ "items" ].( map[ string ]any )
			if schemaType( items ) == "integer" {
				body[ name ] = []any{ number }
			} else {
				body[ name ] = []any{ value }
			}
		case "string":
			switch {
			case strings.HasSuffix( name , "id" ) || strings.HasSuffix( name , "ids" ):
				body[ name ] = value
			case strings.Contains( name , "url" ):
				body[ name ] = "https://probe.invalid/x"
			default:
				body[ name ] = "probe"
			}
		}
	}
	return
}

func schemaType( schema map[ string ]any ) ( kind string ) {
	switch typed := schema[ "type" ].( type ) {
	case string:
		kind = typed
	case []any:
		for _ , each := range typed {
			if text , _ := each.( string ); text != "null" { kind = text }
		}
	}
	return
}

// requestSchema is the JSON body schema of one api.json operation.
func requestSchema( operation map[ string ]any ) ( schema map[ string ]any ) {
	schema = map[ string ]any{}
	body , _ := operation[ "requestBody" ].( map[ string ]any )
	content , _ := body[ "content" ].( map[ string ]any )
	json_body , _ := content[ "application/json" ].( map[ string ]any )
	if found , ok := json_body[ "schema" ].( map[ string ]any ); ok { schema = found }
	return
}

var pathParameter = regexp.MustCompile( `\{([a-z_]+)\}` )

// pathValues are the values tried in a route's path: numbers where only a
// number fits, every value otherwise.
func ( walk *walkFixture ) pathValues( path string ) ( values []string ) {
	names := pathParameter.FindAllStringSubmatch( path , -1 )
	if len( names ) == 0 { return []string{ "" } }
	for _ , name := range names {
		switch name[ 1 ] {
		case "user_id" , "index":
			return []string{ "1" , "2" , "3" }
		case "date":
			return []string{ time.Now().UTC().Format( "2006-01-02" ) }
		}
	}
	values = walk.values
	return
}

func readConfig( t *testing.T , name string ) ( raw []byte ) {
	t.Helper()
	raw , err := os.ReadFile( filepath.Join( ".." , ".." , "config" , name ) )
	if err != nil { t.Fatal( err ) }
	return
}

func loadJSON( t *testing.T , name string ) ( document map[ string ]any ) {
	t.Helper()
	if err := json.Unmarshal( readConfig( t , name ) , &document ); err != nil { t.Fatal( err ) }
	return
}

func TestEveryRouteKeepsInstancesApart( t *testing.T ) {
	if testing.Short() { t.Skip( "the walk calls every route several thousand times" ) }
	walk := newWalkFixture( t )
	other_dir := instances.Dir( walk.cfg.AppDir , walk.other.IID )
	before := fingerprint( t , other_dir )

	type operation struct {
		method , path string
		schema map[ string ]any
	}
	operations := []operation{}
	// From the code, not config/api.json, which an app without openapi lacks.
	spec , _ := apiSpec( t )
	for path , methods := range spec[ "paths" ].( map[ string ]any ) {
		for method , raw := range methods.( map[ string ]any ) {
			details , ok := raw.( map[ string ]any )
			if ok == false { continue }
			key := strings.ToUpper( method ) + " " + path
			if _ , skipped := walkSkipped[ key ]; skipped { continue }
			operations = append( operations , operation{ strings.ToUpper( method ) , path , requestSchema( details ) } )
		}
	}
	// Reads first, so what they see is not already changed by a write.
	sort.SliceStable( operations , func( a , b int ) bool {
		if ( operations[ a ].method == http.MethodGet ) != ( operations[ b ].method == http.MethodGet ) { return operations[ a ].method == http.MethodGet }
		return operations[ a ].method + operations[ a ].path < operations[ b ].method + operations[ b ].path
	} )
	if len( operations ) < 10 { t.Fatalf( "only %d routes" , len( operations ) ) }

	ways := []bool{ false }
	ways = append( ways , true ) // feature:api_keys
	calls := 0
	for _ , each := range operations {
		for _ , value := range walk.pathValues( each.path ) {
			path := pathParameter.ReplaceAllString( each.path , value )
			for _ , person := range walk.people {
				for _ , with_key := range ways {
					walk.ready( t )
					body := fill( each.schema , value )
					sent := path
					if encoded , err := json.Marshal( body ); err == nil { sent += string( encoded ) }
					status , raw := walk.call( t , person , with_key , each.method , path , body )
					calls++
					what := each.method + " " + path + " as the " + person.label
					if with_key { what += " (key)" }
					walk.check( t , what , sent , value , status , raw )
					if each.method != http.MethodGet && status < 300 { walk.dirty = true }
				}
			}
		}
	}

	// >>> feature:mcp
	for _ , raw := range loadJSON( t , "mcp.json" )[ "tools" ].( []any ) {
		tool := raw.( map[ string ]any )
		name := tool[ "name" ].( string )
		schema , _ := tool[ "inputSchema" ].( map[ string ]any )
		for _ , value := range walk.values {
			arguments , _ := json.Marshal( fill( schema , value ) )
			for _ , person := range walk.people {
				walk.ready( t )
				body := map[ string ]any{}
				json.Unmarshal( []byte( callTool( name , string( arguments ) ) ) , &body )
				status , answer := walk.call( t , person , true , http.MethodPost , "/mcp" , body )
				calls++
				what := "tool " + name + "(" + string( arguments ) + ") as the " + person.label
				walk.check( t , what , string( arguments ) , "" , status , answer )
				if walk.isOthers( value ) && strings.Contains( answer , `"isError":false` ) && strings.Contains( string( arguments ) , value ) {
					// A tool given only B's id must fail: nothing in A has it.
					if strings.Contains( answer , `"removed":0` ) == false && strings.Contains( answer , `\"removed\":0` ) == false {
						t.Errorf( "%s: succeeded on B's id: %.300s" , what , answer )
					}
				}
				walk.dirty = true
			}
		}
	}
	// <<< feature:mcp

	if after := fingerprint( t , other_dir ); after != before { t.Fatalf( "B's database or files changed during the walk (%d calls)" , calls ) }
	t.Logf( "%d calls, %d routes" , calls , len( operations ) )
}

// A credential of A's with its scope swapped for B's is nobody, in A and in B.
func TestARelabelledCredentialSignsInNowhere( t *testing.T ) {
	walk := newWalkFixture( t )
	scope := walk.store.Scope()

	login , err := models.IssueLoginToken( walk.store , walk.alice.ID , time.Hour )
	if err != nil { t.Fatal( err ) }
	signed , err := models.RedeemLoginToken( walk.store , login , models.SignInRules{ SessionTTL: time.Hour } )
	if err != nil { t.Fatal( err ) }
	relabelled := walk.other.IID + strings.TrimPrefix( signed.SessionCredential , scope )
	sealed , _ := encryption.ChaChaEncryptString( encryption.SubKey( walk.cfg.SecretKey , encryption.PurposeCookie ) , relabelled )
	alice := &walkCredential{ label: "relabelled" , cookie: walk.cfg.SessionCookieName() + "=" + sealed }
	if status , raw := walk.call( t , alice , false , http.MethodGet , "/api/me" , nil ); status != fiber.StatusUnauthorized { t.Fatalf( "a relabelled session: %d %s" , status , raw ) }

	// >>> feature:api_keys
	key , _ , err := models.IssueAPIKey( walk.store , walk.alice.ID , "mine" , models.RoleUser , time.Hour )
	if err != nil { t.Fatal( err ) }
	alice.key = walk.other.IID + strings.TrimPrefix( key , scope )
	if status , raw := walk.call( t , alice , true , http.MethodGet , "/api/me" , nil ); status != fiber.StatusUnauthorized { t.Fatalf( "a relabelled key: %d %s" , status , raw ) }
	// <<< feature:api_keys
}

// While B is restored, its credentials answer 503 and A's carry on
// (spec INST-38).
func TestAnInstanceBeingRestoredAnswers503AndTheOthersServe( t *testing.T ) {
	walk := newWalkFixture( t )
	walk.ready( t )
	b_admin := &walkCredential{ label: "B" }
	users , _ := models.ListUsers( walk.other_store )
	for _ , user := range users {
		if user.DisplayName == walk.canary { b_admin.cookie = sessionCookie( t , walk.other_store , walk.cfg , user.ID ) }
	}
	if status , _ := walk.call( t , b_admin , false , http.MethodGet , "/api/me" , nil ); status != fiber.StatusOK { t.Fatalf( "B before: %d" , status ) }

	// The fixture holds B's database, which a restore would wait for, so B
	// is taken offline by hand.
	instance , _ := walk.handlers.Instances.Get( walk.other.IID )
	if err := walk.handlers.Instances.SetOffline( instance.IID , true ); err != nil { t.Fatal( err ) }
	defer walk.handlers.Instances.SetOffline( instance.IID , false )

	status , raw := walk.call( t , b_admin , false , http.MethodGet , "/api/me" , nil )
	if status != fiber.StatusServiceUnavailable || strings.Contains( raw , "instance_offline" ) == false { t.Fatalf( "B while offline: %d %s" , status , raw ) }
	if strings.Contains( raw , "CANARY" ) { t.Fatalf( "the 503 says who: %s" , raw ) }
	if status , _ := walk.call( t , walk.people[ 0 ] , false , http.MethodGet , "/api/me" , nil ); status != fiber.StatusOK { t.Fatalf( "A while B is offline: %d" , status ) }
	// >>> feature:api_keys
	// A made-up secret for B gets the same 503: nothing past the scope is read.
	forged := &walkCredential{ label: "forged" }
	forged.key = walk.other.IID + ".1.forged"
	if status , _ := walk.call( t , forged , true , http.MethodGet , "/api/me" , nil ); status != fiber.StatusServiceUnavailable { t.Fatalf( "a forged key for B while offline: %d" , status ) }
	// <<< feature:api_keys
}
