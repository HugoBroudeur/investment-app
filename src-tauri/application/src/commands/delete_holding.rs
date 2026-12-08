use std::sync::Arc;

use invest_core::entities::HoldingId;
use invest_core::ports::PortfolioRepository;

use crate::AppError;

pub struct DeleteHolding {
    repo: Arc<dyn PortfolioRepository>,
}

impl DeleteHolding {
    pub fn new(repo: Arc<dyn PortfolioRepository>) -> Self {
        Self { repo }
    }

    pub fn execute(&self, id: i64) -> Result<(), AppError> {
        Ok(self.repo.delete(HoldingId(id))?)
    }
}
