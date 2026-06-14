use std::path::Path;

use crate::{
    database::DbInterface,
    error::{DBError, PoolError},
};

#[derive(Debug)]
pub struct Pool {
    pool: deadpool_sqlite::Pool,
}

pub struct ObjectWrapper {
    object: deadpool_sqlite::Object,
}

impl ObjectWrapper {
    pub fn new(obj: deadpool_sqlite::Object) -> Self {
        Self { object: obj }
    }

    pub async fn interact<F, R>(&self, f: F) -> Result<R, PoolError>
    where
        F: FnOnce(&mut DbInterface) -> R + Send + 'static,
        R: Send + 'static,
    {
        self.object
            .interact(|conn| {
                // TODO: create database from conn
                let database: &mut DbInterface = conn.into();
                f(database)
            })
            .await
            .map_err(|_| PoolError::DBThreadPanic)
    }

    // pub fn interact(&self) {
    //     self.object.interact(f)
    // }
}

impl Pool {
    pub fn new(path: &Path) -> Self {
        let cfg = deadpool_sqlite::Config::new(path);
        // infallible
        let pool = cfg.create_pool(deadpool_sqlite::Runtime::Tokio1).unwrap();
        Self { pool }
    }

    pub fn close(&self) {
        self.pool.close();
    }

    pub async fn get(&self) -> Result<ObjectWrapper, PoolError> {
        let conn = self.pool.get().await.map_err(|err| match err {
            deadpool_sqlite::PoolError::Timeout(_) => PoolError::PoolTimeout,
            deadpool_sqlite::PoolError::Backend(err) => {
                PoolError::DBError(DBError::from_string(err.to_string()))
            }
            deadpool_sqlite::PoolError::Closed => PoolError::PoolClosed,
            deadpool_sqlite::PoolError::PostCreateHook(err) => {
                PoolError::PoolPostCreateHook(err.to_string())
            }
            _ => unreachable!(),
        })?;
        Ok(ObjectWrapper::new(conn))
    }
}
