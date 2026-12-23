package jobs

import (
	errors "errors"
	fmt "fmt"
	filepath "path/filepath" // feature:backups
	sort "sort"
	strings "strings"
	time "time"

	backup "{{MODULE_PATH}}/server/backup" // feature:backups
	config "{{MODULE_PATH}}/server/config"
	db "{{MODULE_PATH}}/server/db"
	instances "{{MODULE_PATH}}/server/instances"
	logs "{{MODULE_PATH}}/server/logs"
	models "{{MODULE_PATH}}/server/models"
)

const housekeepingInterval = time.Hour

// mirrorInterval is how often every mirror is brought up to date: the
// registry's own tick, so a change reaches the other account within about a
// minute.
const mirrorInterval = tick

// Housekeeping registers the jobs every app has. prune-logs is left out when
// the activity log is off: logs.enabled needs a restart, so it cannot appear
// later.
//
// purge and files run once for control.db and once per active instance
// (PerScope, spec INST-9); instances deletes the files of instances archived
// past instances.purge_after_days.
func Housekeeping( registry *Registry , manager *instances.Manager , logger *logs.Logger , settings *config.Holder ) {
	registry.Register( "purge" , housekeepingInterval , PerScope( manager , purge ) )
	registry.Register( "instances" , housekeepingInterval , purgeInstances( manager , logger , settings ) )
	// >>> feature:logs
	if logger.Enabled() {
		registry.Register( "prune-logs" , housekeepingInterval , pruneLogs( logger ) )
	}
	// <<< feature:logs
	registry.Register( "backup" , housekeepingInterval , scheduledBackup( manager , logger , settings ) ) // feature:backups
	registry.Register( "mirrors" , mirrorInterval , PerScope( manager , syncMirrors ) )
	registry.Register( "files" , housekeepingInterval , PerScope( manager , func( store *db.Store ) Func { return sweepFiles( store , settings ) } ) ) // feature:files
}

// ScopeError is a run that failed in some databases, keyed by scope: "c" for
// control, or an instance's id.
type ScopeError struct {
	Failures map[string]error
}

func ( failure *ScopeError ) scopes() ( scopes []string ) {
	for scope := range failure.Failures { scopes = append( scopes , scope ) }
	sort.Strings( scopes )
	return
}

// Error names every scope that failed and why.
func ( failure *ScopeError ) Error() ( text string ) {
	lines := make( []string , 0 , len( failure.Failures ) )
	for _ , scope := range failure.scopes() { lines = append( lines , fmt.Sprintf( "%s: %v" , scope , failure.Failures[ scope ] ) ) }
	text = strings.Join( lines , "\n" )
	return
}

// Unwrap gives errors.Is every scope's error.
func ( failure *ScopeError ) Unwrap() ( all []error ) {
	for _ , scope := range failure.scopes() { all = append( all , failure.Failures[ scope ] ) }
	return
}

// Instances is the instances it failed in, control left out.
func ( failure *ScopeError ) Instances() ( iids []string ) {
	for _ , scope := range failure.scopes() {
		if scope != instances.ControlScope { iids = append( iids , scope ) }
	}
	return
}

// scopeError is a ScopeError, or nil when nothing failed.
func scopeError( failures map[string]error ) ( err error ) {
	if len( failures ) > 0 { err = &ScopeError{ Failures: failures } }
	return
}

// PerScope runs a job once for control.db and once for each active instance,
// with that database (spec INST-9). One database failing, even by panicking,
// is reported and the rest still run. The note says how many ran, and the
// first database's own note when there is only one.
func PerScope( manager *instances.Manager , job func( store *db.Store ) Func ) ( run Func ) {
	run = func() ( note string , err error ) {
		ran := 0
		failures := manager.EachScope( func( scope string , store *db.Store ) ( run_err error ) {
			store_note , run_err := job( store )()
			ran += 1
			if ran == 1 { note = store_note }
			return
		} )
		if ran > 1 { note = fmt.Sprintf( "ran in %d databases" , ran ) }
		err = scopeError( failures )
		return
	}
	return
}

// purgeInstances deletes, for good, instances archived longer ago than
// instances.purge_after_days (INST-34).
func purgeInstances( manager *instances.Manager , logger *logs.Logger , settings *config.Holder ) ( run Func ) {
	run = func() ( note string , err error ) {
		purged , err := manager.PurgeArchived( time.Now().UTC() , settings.Get().Instances.PurgeAfter )
		note = fmt.Sprintf( "purged %d" , len( purged ) )
		for _ , iid := range purged {
			// Its log went with its directory: close what was still open.
			logger.Drop( iid )
			logger.System( logs.LevelWarn , "instance purged" , map[string]any{ "instance": iid } )
		}
		return
	}
	return
}

// purge drops expired sessions, login links and sign-in challenges, the API
// keys and invite links that have been dead long enough to stop being worth
// listing, and old webhook rows. None of it is a correctness issue -- every one of those is
// already refused on read -- so this only stops the bolt file growing forever.
// Every step runs whatever happens to the one before it.
//
// Its first step is the one exception: accounts whose expiry has passed are
// disabled and their access revoked (models.ExpireAccounts). They already
// stopped working when the time passed; this makes it stick.
func purge( store *db.Store ) ( run Func ) {
	run = func() ( note string , err error ) {
		expired , expired_err := models.ExpireAccounts( store )
		sessions , sessions_err := models.PurgeExpiredSessions( store )
		tokens , tokens_err := models.PurgeExpiredLoginTokens( store )
		note = fmt.Sprintf( "expired %d accounts, removed %d sessions, %d login links" , expired , sessions , tokens )
		err = errors.Join( expired_err , sessions_err , tokens_err )
		views , views_err := models.PurgeViewLinks( store )
		note += fmt.Sprintf( ", %d view links" , views )
		err = errors.Join( err , views_err )
		// >>> feature:api_keys
		keys , keys_err := models.PurgeDeadAPIKeys( store )
		note += fmt.Sprintf( ", %d keys" , keys )
		err = errors.Join( err , keys_err )
		// <<< feature:api_keys
		// >>> feature:invite_links
		invites , invites_err := models.PurgeDeadInviteLinks( store )
		note += fmt.Sprintf( ", %d invite links" , invites )
		err = errors.Join( err , invites_err )
		// <<< feature:invite_links
		// >>> feature:two_factor
		challenges , challenges_err := models.PurgeExpiredChallenges( store )
		note += fmt.Sprintf( ", %d challenges" , challenges )
		err = errors.Join( err , challenges_err )
		// <<< feature:two_factor
		// >>> feature:webhooks
		webhooks , webhooks_err := models.PurgeWebhooks( store )
		note += fmt.Sprintf( ", %d webhook rows" , webhooks )
		err = errors.Join( err , webhooks_err )
		// <<< feature:webhooks
		return
	}
	return
}

// >>> feature:logs
// pruneLogs is the activity log's retention: compress, expire, recycle, in
// the control log and every instance's.
func pruneLogs( logger *logs.Logger ) ( run Func ) {
	run = func() ( note string , err error ) {
		pruned , failures := logger.PruneAll()
		err = scopeError( failures )
		note = fmt.Sprintf( "%d days deleted, %d compressed" , pruned.Deleted , pruned.Compressed )
		if pruned.Deleted > 0 || pruned.Compressed > 0 {
			logger.System( logs.LevelInfo , "logs pruned" , map[string]any{ "deleted": pruned.Deleted , "compressed": pruned.Compressed } )
		}
		return
	}
	return
}
// <<< feature:logs

// >>> feature:backups
// scheduledBackup checks hourly; backups.interval_hours decides whether a
// check makes one. The settings are read on every run, so switching backups on
// needs no restart.
func scheduledBackup( manager *instances.Manager , logger *logs.Logger , settings *config.Holder ) ( run Func ) {
	run = func() ( note string , err error ) {
		cfg := settings.Get()
		if cfg.Backups.Enabled == false {
			note = "off"
			return
		}
		made , removed , err := backup.RunScheduled( manager , cfg )
		if made == nil {
			if err == nil {
				note = "not due"
			}
			return
		}
		note = fmt.Sprintf( "wrote %s, removed %d old" , filepath.Base( made.Path ) , removed )
		logger.System( logs.LevelInfo , "scheduled backup written" , map[string]any{ "path": made.Path , "bytes": made.Bytes , "removed": removed } )
		return
	}
	return
}
// <<< feature:backups

// syncMirrors brings every mirror in one database up to date
// (models.SyncAllMirrors). A mirror that fails keeps its error for the admin
// screen and is tried again next time.
func syncMirrors( store *db.Store ) ( run Func ) {
	run = func() ( note string , err error ) {
		synced , err := models.SyncAllMirrors( store )
		note = fmt.Sprintf( "synced %d mirrors" , synced )
		return
	}
	return
}
