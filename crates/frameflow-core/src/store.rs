use crate::agents::AgentTeam;
use crate::error::{FrameError, Result};
use crate::models::{
    Account, Asset, AssetFilter, AssetKind, AssetScope, GenerationJob, KnowledgeEntry, Publication,
    PublishPlatform, PublishStatus, TikhubCacheEntry, Visibility,
};
use crate::util::{now_rfc3339, sha256_hex};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS schema_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS assets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                path TEXT NOT NULL,
                sha256 TEXT NOT NULL UNIQUE,
                bytes INTEGER NOT NULL,
                mime TEXT,
                width INTEGER,
                height INTEGER,
                duration_ms INTEGER,
                tags TEXT NOT NULL,
                license TEXT,
                source_url TEXT,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS accounts (
                id TEXT PRIMARY KEY,
                platform TEXT NOT NULL,
                display_name TEXT NOT NULL,
                external_id TEXT,
                credential_status TEXT NOT NULL,
                active INTEGER NOT NULL,
                metadata TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS asset_scopes (
                asset_id TEXT PRIMARY KEY REFERENCES assets(id) ON DELETE CASCADE,
                scope TEXT NOT NULL,
                target_ids TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS knowledge_entries (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                tags TEXT NOT NULL,
                source_url TEXT,
                linked_asset_id TEXT,
                scope TEXT NOT NULL,
                scope_ids TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_knowledge_updated ON knowledge_entries(updated_at);
            CREATE TABLE IF NOT EXISTS publications (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                platform TEXT NOT NULL,
                account_id TEXT,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                tags TEXT NOT NULL,
                visibility TEXT NOT NULL,
                status TEXT NOT NULL,
                idempotency_key TEXT NOT NULL,
                snapshot_hash TEXT NOT NULL,
                remote_id TEXT,
                url TEXT,
                video_media_id TEXT,
                cover_media_id TEXT,
                error TEXT,
                raw_response TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                UNIQUE(platform, idempotency_key)
            );
            CREATE INDEX IF NOT EXISTS idx_publications_project ON publications(project_id);
            CREATE TABLE IF NOT EXISTS audit_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                at TEXT NOT NULL,
                action TEXT NOT NULL,
                entity_type TEXT,
                entity_id TEXT,
                detail TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tikhub_cache (
                cache_key TEXT PRIMARY KEY,
                operation TEXT NOT NULL,
                endpoint TEXT NOT NULL,
                params_json TEXT NOT NULL,
                response_json TEXT NOT NULL,
                fetched_at TEXT NOT NULL,
                expires_at TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_tikhub_cache_fetched ON tikhub_cache(fetched_at);
            CREATE TABLE IF NOT EXISTS douyin_own_cache (
                kind TEXT PRIMARY KEY,
                fetched_at TEXT NOT NULL,
                response_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS mandates (
                id TEXT PRIMARY KEY, account TEXT NOT NULL, status TEXT NOT NULL,
                document TEXT NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS one_live_mandate ON mandates(account)
                WHERE status IN ('pending','active','paused');
            CREATE TABLE IF NOT EXISTS mandate_projects (
                project TEXT PRIMARY KEY, mandate TEXT NOT NULL REFERENCES mandates(id)
            );
            CREATE TABLE IF NOT EXISTS mandate_attempts (
                account TEXT NOT NULL, date TEXT NOT NULL, publication TEXT NOT NULL,
                PRIMARY KEY(account,date,publication)
            );
            CREATE TABLE IF NOT EXISTS media_generation_jobs (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                scene_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                protocol TEXT NOT NULL,
                model TEXT NOT NULL,
                prompt TEXT NOT NULL,
                params_json TEXT NOT NULL,
                style TEXT NOT NULL,
                base_revision TEXT NOT NULL,
                status TEXT NOT NULL,
                remote_id TEXT,
                asset_id TEXT,
                error TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_generation_jobs_project
                ON media_generation_jobs(project_id, created_at);
            CREATE TABLE IF NOT EXISTS agent_teams (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                document TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT OR IGNORE INTO schema_meta(key, value) VALUES ('schema_version', '1');
            "#,
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| FrameError::Conflict("数据库连接锁已失效。".into()))
    }

    // ---------- Assets ----------

    pub fn upsert_asset(&self, asset: &Asset) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            r#"INSERT INTO assets (id, name, kind, path, sha256, bytes, mime, width, height, duration_ms, tags, license, source_url, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
               ON CONFLICT(id) DO UPDATE SET
                 name=excluded.name, kind=excluded.kind, path=excluded.path, sha256=excluded.sha256,
                 bytes=excluded.bytes, mime=excluded.mime, width=excluded.width, height=excluded.height,
                 duration_ms=excluded.duration_ms, tags=excluded.tags, license=excluded.license,
                 source_url=excluded.source_url"#,
            params![
                asset.id,
                asset.name,
                asset_kind_str(asset.kind),
                asset.path,
                asset.sha256,
                asset.bytes as i64,
                asset.mime,
                asset.width,
                asset.height,
                asset.duration_ms.map(|value| value as i64),
                serde_json::to_string(&asset.tags)?,
                asset.license,
                asset.source_url,
                asset.created_at,
            ],
        )?;
        tx.execute(
            r#"INSERT INTO asset_scopes (asset_id, scope, target_ids) VALUES (?1, ?2, ?3)
               ON CONFLICT(asset_id) DO UPDATE SET scope=excluded.scope, target_ids=excluded.target_ids"#,
            params![
                asset.id,
                asset.scope.as_str(),
                serde_json::to_string(&asset.scope_ids)?,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn find_asset_by_sha(&self, sha256: &str) -> Result<Option<Asset>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT a.id, a.name, a.kind, a.path, a.sha256, a.bytes, a.mime, a.width, a.height, a.duration_ms, a.tags, a.license, a.source_url, a.created_at, COALESCE(s.scope, 'global'), COALESCE(s.target_ids, '[]') FROM assets a LEFT JOIN asset_scopes s ON s.asset_id = a.id WHERE a.sha256 = ?1",
                params![sha256],
                map_asset,
            )
            .optional()?;
        row.transpose()
    }

    pub fn get_asset(&self, id: &str) -> Result<Option<Asset>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT a.id, a.name, a.kind, a.path, a.sha256, a.bytes, a.mime, a.width, a.height, a.duration_ms, a.tags, a.license, a.source_url, a.created_at, COALESCE(s.scope, 'global'), COALESCE(s.target_ids, '[]') FROM assets a LEFT JOIN asset_scopes s ON s.asset_id = a.id WHERE a.id = ?1",
                params![id],
                map_asset,
            )
            .optional()?;
        row.transpose()
    }

    pub fn list_assets(&self, filter: &AssetFilter) -> Result<Vec<Asset>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT a.id, a.name, a.kind, a.path, a.sha256, a.bytes, a.mime, a.width, a.height, a.duration_ms, a.tags, a.license, a.source_url, a.created_at, COALESCE(s.scope, 'global'), COALESCE(s.target_ids, '[]') FROM assets a LEFT JOIN asset_scopes s ON s.asset_id = a.id ORDER BY a.created_at DESC, a.id ASC",
        )?;
        let rows = stmt.query_map([], map_asset)?;
        let mut assets = Vec::new();
        for row in rows {
            let asset = row??;
            if let Some(kind) = filter.kind {
                if asset.kind != kind {
                    continue;
                }
            }
            if let Some(tag) = &filter.tag {
                let wanted = tag.trim().trim_start_matches('#').to_lowercase();
                if !asset.tags.iter().any(|item| item.to_lowercase() == wanted) {
                    continue;
                }
            }
            if let Some(query) = &filter.query {
                let needle = query.to_lowercase();
                let haystack = format!(
                    "{} {} {} {}",
                    asset.name,
                    asset.tags.join(" "),
                    asset.license.clone().unwrap_or_default(),
                    asset.source_url.clone().unwrap_or_default()
                )
                .to_lowercase();
                if !haystack.contains(&needle) {
                    continue;
                }
            }
            assets.push(asset);
        }
        Ok(assets)
    }

    pub fn delete_asset(&self, id: &str) -> Result<bool> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM asset_scopes WHERE asset_id = ?1", params![id])?;
        let removed = tx.execute("DELETE FROM assets WHERE id = ?1", params![id])? > 0;
        tx.commit()?;
        Ok(removed)
    }

    // ---------- Knowledge cards (Wiki-style local knowledge base) ----------

    pub fn upsert_knowledge(&self, entry: &KnowledgeEntry) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO knowledge_entries (id, title, body, tags, source_url, linked_asset_id, scope, scope_ids, created_at, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
               ON CONFLICT(id) DO UPDATE SET
                 title=excluded.title, body=excluded.body, tags=excluded.tags,
                 source_url=excluded.source_url, linked_asset_id=excluded.linked_asset_id,
                 scope=excluded.scope, scope_ids=excluded.scope_ids, updated_at=excluded.updated_at"#,
            params![
                entry.id,
                entry.title,
                entry.body,
                serde_json::to_string(&entry.tags)?,
                entry.source_url,
                entry.linked_asset_id,
                entry.scope.as_str(),
                serde_json::to_string(&entry.scope_ids)?,
                entry.created_at,
                entry.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_knowledge(&self, id: &str) -> Result<Option<KnowledgeEntry>> {
        let conn = self.lock()?;
        let entry = conn
            .query_row(
                "SELECT id, title, body, tags, source_url, linked_asset_id, scope, scope_ids, created_at, updated_at FROM knowledge_entries WHERE id = ?1",
                params![id],
                map_knowledge,
            )
            .optional()?;
        entry.transpose()
    }

    pub fn list_knowledge(&self) -> Result<Vec<KnowledgeEntry>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, body, tags, source_url, linked_asset_id, scope, scope_ids, created_at, updated_at FROM knowledge_entries ORDER BY updated_at DESC, id ASC",
        )?;
        let rows = stmt.query_map([], map_knowledge)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row??);
        }
        Ok(entries)
    }

    pub fn delete_knowledge(&self, id: &str) -> Result<bool> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM knowledge_entries WHERE id = ?1", params![id])? > 0)
    }

    // ---------- Accounts ----------

    pub fn upsert_account(&self, account: &Account) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO accounts (id, platform, display_name, external_id, credential_status, active, metadata, created_at, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
               ON CONFLICT(id) DO UPDATE SET
                 platform=excluded.platform, display_name=excluded.display_name, external_id=excluded.external_id,
                 credential_status=excluded.credential_status, active=excluded.active, metadata=excluded.metadata,
                 updated_at=excluded.updated_at"#,
            params![
                account.id,
                account.platform,
                account.display_name,
                account.external_id,
                account.credential_status,
                if account.active { 1_i64 } else { 0_i64 },
                serde_json::to_string(&account.metadata)?,
                account.created_at,
                account.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_account(&self, id: &str) -> Result<Option<Account>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, platform, display_name, external_id, credential_status, active, metadata, created_at, updated_at FROM accounts WHERE id = ?1",
                params![id],
                map_account,
            )
            .optional()?;
        row.transpose()
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, platform, display_name, external_id, credential_status, active, metadata, created_at, updated_at FROM accounts ORDER BY updated_at DESC, id ASC",
        )?;
        let rows = stmt.query_map([], map_account)?;
        let mut accounts = Vec::new();
        for row in rows {
            accounts.push(row??);
        }
        Ok(accounts)
    }

    pub fn delete_account(&self, id: &str) -> Result<bool> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])? > 0)
    }

    // ---------- Publications ----------

    pub fn insert_publication(&self, publication: &Publication) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO publications
               (id, project_id, platform, account_id, title, description, tags, visibility, status, idempotency_key, snapshot_hash, remote_id, url, video_media_id, cover_media_id, error, raw_response, created_at, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)"#,
            params![
                publication.id,
                publication.project_id,
                publication.platform.as_str(),
                publication.account_id,
                publication.title,
                publication.description,
                serde_json::to_string(&publication.tags)?,
                publication.visibility.as_str(),
                publication.status.as_str(),
                publication.idempotency_key,
                publication.snapshot_hash,
                publication.remote_id,
                publication.url,
                publication.video_media_id,
                publication.cover_media_id,
                publication.error,
                publication.raw_response.as_ref().map(serde_json::to_string).transpose()?,
                publication.created_at,
                publication.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_publication(&self, publication: &Publication) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"UPDATE publications SET
                 account_id=?2, title=?3, description=?4, tags=?5, visibility=?6, status=?7,
                 remote_id=?8, url=?9, video_media_id=?10, cover_media_id=?11, error=?12,
                 raw_response=?13, updated_at=?14
               WHERE id=?1"#,
            params![
                publication.id,
                publication.account_id,
                publication.title,
                publication.description,
                serde_json::to_string(&publication.tags)?,
                publication.visibility.as_str(),
                publication.status.as_str(),
                publication.remote_id,
                publication.url,
                publication.video_media_id,
                publication.cover_media_id,
                publication.error,
                publication
                    .raw_response
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()?,
                publication.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_publication(&self, id: &str) -> Result<Option<Publication>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, project_id, platform, account_id, title, description, tags, visibility, status, idempotency_key, snapshot_hash, remote_id, url, video_media_id, cover_media_id, error, raw_response, created_at, updated_at FROM publications WHERE id = ?1",
                params![id],
                map_publication,
            )
            .optional()?;
        row.transpose()
    }

    pub fn find_publication_by_key(
        &self,
        platform: &str,
        key: &str,
    ) -> Result<Option<Publication>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, project_id, platform, account_id, title, description, tags, visibility, status, idempotency_key, snapshot_hash, remote_id, url, video_media_id, cover_media_id, error, raw_response, created_at, updated_at FROM publications WHERE platform = ?1 AND idempotency_key = ?2",
                params![platform, key],
                map_publication,
            )
            .optional()?;
        row.transpose()
    }

    pub fn list_publications(&self, project_id: Option<&str>) -> Result<Vec<Publication>> {
        let conn = self.lock()?;
        let mut publications = Vec::new();
        if let Some(project_id) = project_id {
            let mut stmt = conn.prepare(
                "SELECT id, project_id, platform, account_id, title, description, tags, visibility, status, idempotency_key, snapshot_hash, remote_id, url, video_media_id, cover_media_id, error, raw_response, created_at, updated_at FROM publications WHERE project_id = ?1 ORDER BY created_at DESC, id DESC",
            )?;
            let rows = stmt.query_map(params![project_id], map_publication)?;
            for row in rows {
                publications.push(row??);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, project_id, platform, account_id, title, description, tags, visibility, status, idempotency_key, snapshot_hash, remote_id, url, video_media_id, cover_media_id, error, raw_response, created_at, updated_at FROM publications ORDER BY created_at DESC, id DESC",
            )?;
            let rows = stmt.query_map([], map_publication)?;
            for row in rows {
                publications.push(row??);
            }
        }
        Ok(publications)
    }

    // ---------- Audit ----------

    pub fn audit(
        &self,
        action: &str,
        entity_type: &str,
        entity_id: &str,
        detail: serde_json::Value,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO audit_events (at, action, entity_type, entity_id, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                now_rfc3339(),
                action,
                entity_type,
                entity_id,
                serde_json::to_string(&detail)?,
            ],
        )?;
        Ok(())
    }

    // ---------- TikHub local response cache ----------

    pub fn get_tikhub_cache(&self, cache_key: &str) -> Result<Option<TikhubCacheEntry>> {
        let conn = self.lock()?;
        let entry = conn
            .query_row(
                "SELECT cache_key, operation, endpoint, params_json, response_json, fetched_at, expires_at FROM tikhub_cache WHERE cache_key = ?1",
                params![cache_key],
                map_tikhub_cache,
            )
            .optional()?;
        entry.transpose()
    }

    pub fn upsert_tikhub_cache(&self, entry: &TikhubCacheEntry) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO tikhub_cache (cache_key, operation, endpoint, params_json, response_json, fetched_at, expires_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
               ON CONFLICT(cache_key) DO UPDATE SET
                 operation=excluded.operation, endpoint=excluded.endpoint, params_json=excluded.params_json,
                 response_json=excluded.response_json, fetched_at=excluded.fetched_at, expires_at=excluded.expires_at"#,
            params![
                entry.cache_key,
                entry.operation,
                entry.endpoint,
                serde_json::to_string(&entry.params)?,
                serde_json::to_string(&entry.response)?,
                entry.fetched_at,
                entry.expires_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_tikhub_cache(&self, limit: usize) -> Result<Vec<TikhubCacheEntry>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT cache_key, operation, endpoint, params_json, response_json, fetched_at, expires_at FROM tikhub_cache ORDER BY fetched_at DESC, cache_key LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.min(1000) as i64], map_tikhub_cache)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row??);
        }
        Ok(entries)
    }

    pub fn count_tikhub_cache(&self) -> Result<u64> {
        let conn = self.lock()?;
        Ok(conn.query_row("SELECT COUNT(*) FROM tikhub_cache", [], |row| row.get(0))?)
    }

    pub fn clear_tikhub_cache(&self) -> Result<usize> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM tikhub_cache", [])?)
    }

    /// Official CLI read-only snapshots are kept separately from TikHub's
    /// cache: they are not a paid service and clearing external cache must
    /// not discard the user's own work data.
    pub fn get_douyin_own_cache(&self, kind: &str) -> Result<Option<(String, serde_json::Value)>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT fetched_at, response_json FROM douyin_own_cache WHERE kind = ?1",
            [kind],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
        .map(|(fetched_at, json)| Ok((fetched_at, serde_json::from_str(&json)?)))
        .transpose()
    }

    pub fn upsert_douyin_own_cache(
        &self,
        kind: &str,
        fetched_at: &str,
        response: &serde_json::Value,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO douyin_own_cache(kind, fetched_at, response_json) VALUES(?1, ?2, ?3)
             ON CONFLICT(kind) DO UPDATE SET fetched_at=excluded.fetched_at, response_json=excluded.response_json",
            params![kind, fetched_at, serde_json::to_string(response)?],
        )?;
        Ok(())
    }

    pub fn clear_douyin_own_cache(&self) -> Result<usize> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM douyin_own_cache", [])?)
    }
}

fn map_tikhub_cache(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<TikhubCacheEntry>> {
    let params_json: String = row.get(3)?;
    let response_json: String = row.get(4)?;
    let params = serde_json::from_str(&params_json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(err))
    })?;
    let response = serde_json::from_str(&response_json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(Ok(TikhubCacheEntry {
        cache_key: row.get(0)?,
        operation: row.get(1)?,
        endpoint: row.get(2)?,
        params,
        response,
        fetched_at: row.get(5)?,
        expires_at: row.get(6)?,
    }))
}

fn asset_kind_str(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Image => "image",
        AssetKind::Video => "video",
        AssetKind::Audio => "audio",
        AssetKind::Music => "music",
        AssetKind::Document => "document",
        AssetKind::Other => "other",
    }
}

fn parse_asset_kind(value: &str) -> Option<AssetKind> {
    Some(match value {
        "image" => AssetKind::Image,
        "video" => AssetKind::Video,
        "audio" => AssetKind::Audio,
        "music" => AssetKind::Music,
        "document" => AssetKind::Document,
        "other" => AssetKind::Other,
        _ => return None,
    })
}

fn map_knowledge(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<KnowledgeEntry>> {
    let tags_json: String = row.get(3)?;
    let scope_text: String = row.get(6)?;
    let scope_ids_json: String = row.get(7)?;
    let tags: Vec<String> = match serde_json::from_str(&tags_json) {
        Ok(tags) => tags,
        Err(err) => return Ok(Err(err.into())),
    };
    let scope_ids: Vec<String> = match serde_json::from_str(&scope_ids_json) {
        Ok(ids) => ids,
        Err(err) => return Ok(Err(err.into())),
    };
    let Some(scope) = AssetScope::parse(&scope_text) else {
        return Ok(Err(FrameError::Validation(
            "知识卡片的适用范围无法识别，请检查工作区数据。".into(),
        )));
    };
    Ok(Ok(KnowledgeEntry {
        id: row.get(0)?,
        title: row.get(1)?,
        body: row.get(2)?,
        tags,
        source_url: row.get(4)?,
        linked_asset_id: row.get(5)?,
        scope,
        scope_ids,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    }))
}

fn map_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Asset>> {
    let kind: String = row.get(2)?;
    let tags: String = row.get(10)?;
    let bytes: i64 = row.get(5)?;
    let duration_ms: Option<i64> = row.get(9)?;
    let Some(kind) = parse_asset_kind(&kind) else {
        return Ok(Err(FrameError::Database(rusqlite::Error::InvalidQuery)));
    };
    let tags = match serde_json::from_str(&tags) {
        Ok(tags) => tags,
        Err(err) => return Ok(Err(err.into())),
    };
    let scope_text: String = row.get(14)?;
    let target_ids_json: String = row.get(15)?;
    let scope_ids: Vec<String> = match serde_json::from_str(&target_ids_json) {
        Ok(ids) => ids,
        Err(err) => return Ok(Err(err.into())),
    };
    let Some(scope) = AssetScope::parse(&scope_text) else {
        return Ok(Err(FrameError::Validation(
            "素材的适用范围无法识别，请检查工作区数据。".into(),
        )));
    };
    Ok(Ok(Asset {
        id: row.get(0)?,
        name: row.get(1)?,
        kind,
        path: row.get(3)?,
        sha256: row.get(4)?,
        bytes: bytes.max(0) as u64,
        mime: row.get(6)?,
        width: row.get(7)?,
        height: row.get(8)?,
        duration_ms: duration_ms.map(|value| value.max(0) as u64),
        tags,
        license: row.get(11)?,
        source_url: row.get(12)?,
        scope,
        scope_ids,
        created_at: row.get(13)?,
    }))
}

fn map_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Account>> {
    let metadata: String = row.get(6)?;
    let metadata = match serde_json::from_str(&metadata) {
        Ok(value) => value,
        Err(err) => return Ok(Err(err.into())),
    };
    Ok(Ok(Account {
        id: row.get(0)?,
        platform: row.get(1)?,
        display_name: row.get(2)?,
        external_id: row.get(3)?,
        credential_status: row.get(4)?,
        active: row.get::<_, i64>(5)? != 0,
        metadata,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    }))
}

fn parse_platform(value: &str) -> Option<PublishPlatform> {
    match value {
        "douyin" => Some(PublishPlatform::Douyin),
        "command" => Some(PublishPlatform::Command),
        _ => None,
    }
}

fn parse_visibility(value: &str) -> Option<Visibility> {
    match value {
        "public" => Some(Visibility::Public),
        "private" => Some(Visibility::Private),
        "friends" => Some(Visibility::Friends),
        _ => None,
    }
}

fn map_publication(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Publication>> {
    let platform: String = row.get(2)?;
    let tags: String = row.get(6)?;
    let visibility: String = row.get(7)?;
    let status: String = row.get(8)?;
    let raw: Option<String> = row.get(16)?;
    let Some(platform) = parse_platform(&platform) else {
        return Ok(Err(FrameError::Database(rusqlite::Error::InvalidQuery)));
    };
    let Some(visibility) = parse_visibility(&visibility) else {
        return Ok(Err(FrameError::Database(rusqlite::Error::InvalidQuery)));
    };
    let Some(status) = PublishStatus::parse(&status) else {
        return Ok(Err(FrameError::Database(rusqlite::Error::InvalidQuery)));
    };
    let tags: Vec<String> = match serde_json::from_str(&tags) {
        Ok(tags) => tags,
        Err(err) => return Ok(Err(err.into())),
    };
    let raw_response = match raw {
        Some(raw) => match serde_json::from_str(&raw) {
            Ok(value) => Some(value),
            Err(err) => return Ok(Err(err.into())),
        },
        None => None,
    };
    Ok(Ok(Publication {
        id: row.get(0)?,
        project_id: row.get(1)?,
        platform,
        account_id: row.get(3)?,
        title: row.get(4)?,
        description: row.get(5)?,
        tags,
        visibility,
        status,
        idempotency_key: row.get(9)?,
        snapshot_hash: row.get(10)?,
        remote_id: row.get(11)?,
        url: row.get(12)?,
        video_media_id: row.get(13)?,
        cover_media_id: row.get(14)?,
        error: row.get(15)?,
        raw_response,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    }))
}

pub fn idempotency_key(platform: &str, snapshot_hash: &str) -> String {
    sha256_hex(format!("{platform}:{snapshot_hash}").as_bytes())
}

/// Statuses that still have (or can recover) a remote task. `submitting`
/// without a remote id is handled separately by the recovery tick.
impl Store {
    pub fn upsert_generation_job(&self, job: &GenerationJob) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO media_generation_jobs
               (id, project_id, scene_id, kind, protocol, model, prompt, params_json, style,
                base_revision, status, remote_id, asset_id, error, created_at, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
               ON CONFLICT(id) DO UPDATE SET
                 protocol=excluded.protocol, model=excluded.model, prompt=excluded.prompt,
                 params_json=excluded.params_json, style=excluded.style, status=excluded.status,
                 remote_id=excluded.remote_id, asset_id=excluded.asset_id, error=excluded.error,
                 updated_at=excluded.updated_at"#,
            params![
                job.id,
                job.project_id,
                job.scene_id,
                job.kind,
                job.protocol,
                job.model,
                job.prompt,
                serde_json::to_string(&job.params).unwrap_or_else(|_| "null".into()),
                job.style,
                job.base_revision,
                job.status,
                job.remote_id,
                job.asset_id,
                job.error,
                job.created_at,
                job.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_generation_job(&self, id: &str) -> Result<Option<GenerationJob>> {
        let conn = self.lock()?;
        let job = conn
            .query_row(
                "SELECT id, project_id, scene_id, kind, protocol, model, prompt, params_json,
                        style, base_revision, status, remote_id, asset_id, error, created_at, updated_at
                   FROM media_generation_jobs WHERE id = ?1",
                [id],
                map_generation_job,
            )
            .optional()?;
        Ok(job)
    }

    /// Newest first. `active_only` keeps the recoverable statuses only.
    pub fn list_generation_jobs(&self, project_id: Option<&str>, active_only: bool) -> Result<Vec<GenerationJob>> {
        let conn = self.lock()?;
        let sql = format!(
            "SELECT id, project_id, scene_id, kind, protocol, model, prompt, params_json,
                    style, base_revision, status, remote_id, asset_id, error, created_at, updated_at
               FROM media_generation_jobs
              WHERE (?1 IS NULL OR project_id = ?1)
                AND (?2 = 0 OR status IN ('prepared','submitting','submitted','running','downloading'))
              ORDER BY created_at DESC, rowid DESC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![project_id, if active_only { 1 } else { 0 }], map_generation_job)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    // ---------- Agent team blueprints ----------

    pub fn list_agent_teams(&self) -> Result<Vec<AgentTeam>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT document FROM agent_teams ORDER BY updated_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut teams = Vec::new();
        for row in rows {
            teams.push(serde_json::from_str(&row?)?);
        }
        Ok(teams)
    }

    pub fn get_agent_team(&self, id: &str) -> Result<Option<AgentTeam>> {
        let conn = self.lock()?;
        let document: Option<String> = conn
            .query_row(
                "SELECT document FROM agent_teams WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        match document {
            Some(text) => Ok(Some(serde_json::from_str(&text)?)),
            None => Ok(None),
        }
    }

    pub fn upsert_agent_team(&self, team: &AgentTeam) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO agent_teams(id, name, document, updated_at) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, document = excluded.document, updated_at = excluded.updated_at",
            params![team.id, team.name, serde_json::to_string(team)?, team.updated_at],
        )?;
        Ok(())
    }

    pub fn delete_agent_team(&self, id: &str) -> Result<bool> {
        let conn = self.lock()?;
        let deleted = conn.execute("DELETE FROM agent_teams WHERE id = ?1", [id])?;
        Ok(deleted > 0)
    }
}

fn map_generation_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<GenerationJob> {
    let params_json: String = row.get(7)?;
    Ok(GenerationJob {
        id: row.get(0)?,
        project_id: row.get(1)?,
        scene_id: row.get(2)?,
        kind: row.get(3)?,
        protocol: row.get(4)?,
        model: row.get(5)?,
        prompt: row.get(6)?,
        params: serde_json::from_str(&params_json).unwrap_or(serde_json::Value::Null),
        style: row.get(8)?,
        base_revision: row.get(9)?,
        status: row.get(10)?,
        remote_id: row.get(11)?,
        asset_id: row.get(12)?,
        error: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PublishPlatform, Visibility};

    fn temp_db() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("state.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn round_trips_publication() {
        let (_dir, store) = temp_db();
        let now = now_rfc3339();
        let publication = Publication {
            id: "pub-1".into(),
            project_id: "proj-1".into(),
            platform: PublishPlatform::Douyin,
            account_id: None,
            title: "标题".into(),
            description: "简介".into(),
            tags: vec!["AI工具".into()],
            visibility: Visibility::Private,
            status: PublishStatus::Prepared,
            idempotency_key: "key-1".into(),
            snapshot_hash: "snap".into(),
            remote_id: None,
            url: None,
            video_media_id: None,
            cover_media_id: None,
            error: None,
            raw_response: Some(serde_json::json!({"ok": true})),
            created_at: now.clone(),
            updated_at: now,
        };
        store.insert_publication(&publication).unwrap();
        let loaded = store.get_publication("pub-1").unwrap().unwrap();
        assert_eq!(loaded, publication);
        assert_eq!(
            store
                .find_publication_by_key("douyin", "key-1")
                .unwrap()
                .unwrap()
                .id,
            "pub-1"
        );
    }
}
