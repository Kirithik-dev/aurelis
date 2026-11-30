use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::database::Database;
use crate::domain::AirPairedDeviceInfo;
use crate::errors::AppError;

pub fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone)]
pub struct AirDeviceRepository {
    db: Database,
}

impl AirDeviceRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn save_paired_device(
        &self,
        device_id: &str,
        device_name: &str,
        token_hash: &str,
    ) -> Result<AirPairedDeviceInfo, AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO air_paired_devices (device_id, device_name, token_hash, last_seq)
             VALUES (?1, ?2, ?3, 0)
             ON CONFLICT(device_id) DO UPDATE SET
                device_name = excluded.device_name,
                token_hash = excluded.token_hash,
                last_seq = 0,
                last_seen_at = datetime('now')",
            params![device_id, device_name, token_hash],
        )
        .map_err(|err| AppError::Database(format!("Failed to persist paired AIR device: {err}")))?;

        conn.query_row(
            "SELECT device_id, device_name, created_at, last_seen_at
             FROM air_paired_devices WHERE device_id = ?1",
            [device_id],
            |row| {
                Ok(AirPairedDeviceInfo {
                    device_id: row.get(0)?,
                    device_name: row.get(1)?,
                    created_at: row.get(2)?,
                    last_seen_at: row.get(3)?,
                    is_connected: true,
                })
            },
        )
        .map_err(|err| AppError::Database(format!("Failed to reload paired AIR device: {err}")))
    }

    pub fn get_latest_device(&self) -> Result<Option<AirPairedDeviceInfo>, AppError> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT device_id, device_name, created_at, last_seen_at
             FROM air_paired_devices
             ORDER BY last_seen_at DESC
             LIMIT 1",
            [],
            |row| {
                Ok(AirPairedDeviceInfo {
                    device_id: row.get(0)?,
                    device_name: row.get(1)?,
                    created_at: row.get(2)?,
                    last_seen_at: row.get(3)?,
                    is_connected: false,
                })
            },
        )
        .optional()
        .map_err(|err| AppError::Database(format!("Failed to query paired AIR device: {err}")))
    }

    /// Authenticates `device_id` + `raw_token` and enforces strictly increasing `seq` against replays.
    pub fn authenticate_and_advance_seq(
        &self,
        device_id: &str,
        raw_token: &str,
        seq: u64,
    ) -> Result<String, AuthFailure> {
        let presented_hash = hash_session_token(raw_token);
        let mut conn = self.db.lock().map_err(|_| AuthFailure::Internal)?;
        let tx = conn.transaction().map_err(|_| AuthFailure::Internal)?;

        let row: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT device_name, token_hash, last_seq
                 FROM air_paired_devices WHERE device_id = ?1",
                [device_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|_| AuthFailure::Internal)?;

        let Some((device_name, stored_hash, last_seq)) = row else {
            return Err(AuthFailure::UnknownDevice);
        };

        if !constant_time_eq(&presented_hash, &stored_hash) {
            return Err(AuthFailure::InvalidToken);
        }

        let seq_i64 = i64::try_from(seq).map_err(|_| AuthFailure::ReplayDetected)?;
        if seq_i64 <= last_seq {
            return Err(AuthFailure::ReplayDetected);
        }

        tx.execute(
            "UPDATE air_paired_devices
             SET last_seq = ?2, last_seen_at = datetime('now')
             WHERE device_id = ?1",
            params![device_id, seq_i64],
        )
        .map_err(|_| AuthFailure::Internal)?;

        tx.commit().map_err(|_| AuthFailure::Internal)?;
        Ok(device_name)
    }

    /// Authenticates `device_id` + `raw_token` for status polling without advancing the command `seq`.
    pub fn authenticate_for_status(
        &self,
        device_id: &str,
        raw_token: &str,
    ) -> Result<String, AuthFailure> {
        let presented_hash = hash_session_token(raw_token);
        let conn = self.db.lock().map_err(|_| AuthFailure::Internal)?;

        let row: Option<(String, String)> = conn
            .query_row(
                "SELECT device_name, token_hash
                 FROM air_paired_devices WHERE device_id = ?1",
                [device_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| AuthFailure::Internal)?;

        let Some((device_name, stored_hash)) = row else {
            return Err(AuthFailure::UnknownDevice);
        };

        if !constant_time_eq(&presented_hash, &stored_hash) {
            return Err(AuthFailure::InvalidToken);
        }

        Ok(device_name)
    }

    pub fn touch_device_seq_reset(&self, device_id: &str) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE air_paired_devices SET last_seq = 0, last_seen_at = datetime('now') WHERE device_id = ?1",
            [device_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to reset AIR device seq: {err}")))?;
        Ok(())
    }

    pub fn forget_all(&self) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM air_paired_devices", [])
            .map_err(|err| {
                AppError::Database(format!("Failed to clear paired AIR devices: {err}"))
            })?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFailure {
    UnknownDevice,
    InvalidToken,
    ReplayDetected,
    Internal,
}
