use crate::{AppError, FieldError};
use serde::{Deserialize, Serialize};
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct PageRequest {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
}
impl Default for PageRequest {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
        }
    }
}
#[derive(Serialize)]
pub struct Pagination {
    pub page: u64,
    pub page_size: u32,
    pub total: u64,
    pub total_pages: u64,
    pub has_next: bool,
}
impl PageRequest {
    fn invalid(field: &str) -> AppError {
        AppError::Validation(vec![FieldError {
            field: field.into(),
            code: "INVALID".into(),
            message: "Invalid pagination field".into(),
        }])
    }
    pub fn offset(&self, max_offset: u64) -> Result<u64, AppError> {
        if self.page == 0 {
            return Err(Self::invalid("page"));
        }
        if !(1..=100).contains(&self.page_size) {
            return Err(Self::invalid("page_size"));
        }
        self.page
            .checked_sub(1)
            .and_then(|p| p.checked_mul(u64::from(self.page_size)))
            .filter(|o| *o <= max_offset)
            .ok_or_else(|| Self::invalid("page"))
    }
    pub fn sort_columns(
        &self,
        allowed: &[&'static str],
    ) -> Result<Vec<(&'static str, bool)>, AppError> {
        let mut result = Vec::new();
        for term in self.sort.as_deref().unwrap_or("id").split(',') {
            let (name, desc) = term.strip_prefix('-').map_or((term, false), |s| (s, true));
            let column = *allowed
                .iter()
                .find(|col| **col == name)
                .ok_or_else(|| Self::invalid("sort"))?;
            if result.iter().any(|(c, _)| *c == column) {
                return Err(Self::invalid("sort"));
            }
            result.push((column, desc));
        }
        if !result.iter().any(|(col, _)| *col == "id") {
            result.push(("id", false));
        }
        Ok(result)
    }
    pub fn pagination(&self, total: u64) -> Pagination {
        let pages = total.div_ceil(u64::from(self.page_size.max(1)));
        Pagination {
            page: self.page,
            page_size: self.page_size,
            total,
            total_pages: pages,
            has_next: self.page < pages,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries_and_sort() {
        let mut p = PageRequest::default();
        assert_eq!(p.offset(100000).unwrap(), 0);
        p.page = 0;
        assert!(p.offset(100000).is_err());
        p.page = u64::MAX;
        assert!(p.offset(u64::MAX).is_err());
        p.page = 1;
        p.page_size = 101;
        assert!(p.offset(100000).is_err());
        p.page_size = 20;
        p.sort = Some("-created_at".into());
        assert_eq!(
            p.sort_columns(&["created_at", "id"]).unwrap(),
            vec![("created_at", true), ("id", false)]
        );
        p.sort = Some("id;DROP TABLE roles".into());
        assert!(p.sort_columns(&["id"]).is_err());
        assert_eq!(p.pagination(0).total_pages, 0);
    }
}
