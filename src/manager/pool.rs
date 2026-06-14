use std::path::Path;

use crate::database::Database;

pub struct Pool {
    pool: deadpool_sqlite::Pool,
}

pub enum PoolError {
    Timeout,
    Backend(String),
    Closed,
    PostCreateHook(String),
}

pub struct ObjectWrapper {
    object: deadpool_sqlite::Object,
}

impl ObjectWrapper {
    pub fn new(obj: deadpool_sqlite::Object) -> Self {
        Self { object: obj }
    }

    pub async fn interact<F, R>(&self, f: F) -> Result<R, deadpool_sqlite::InteractError>
    where
        F: FnOnce(&mut Database) -> R + Send + 'static,
        R: Send + 'static,
    {
        self.object
            .interact(|conn| {
                // TODO: create database from conn
                let database: &mut Database = conn.into();
                f(database)
            })
            .await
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
            deadpool_sqlite::PoolError::Timeout(_) => PoolError::Timeout,
            deadpool_sqlite::PoolError::Backend(err) => PoolError::Backend(err.to_string()),
            deadpool_sqlite::PoolError::Closed => PoolError::Closed,
            deadpool_sqlite::PoolError::PostCreateHook(err) => {
                PoolError::PostCreateHook(err.to_string())
            }
            _ => unreachable!(),
        })?;
        Ok(ObjectWrapper::new(conn))
    }
}
