use database::{SqlParam, identifier};
use kernel::ddd::{Criteria, Scalar};
use time::OffsetDateTime;
use uuid::Uuid;

/// A specification's logical field names to physical columns. A column may be qualified
/// (`m.role`), so the fragment slots into a query that owns its own FROM and JOINs.
pub type ColumnMap = [(&'static str, &'static str)];

/// A field the column map does not name: a programmer error, so callers raise it as a defect.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("UnmappedCriteriaField: no column for field '{field}'")]
pub struct UnmappedCriteriaField {
    pub field: String,
}

/// A parameter a fragment binds.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Uuid(Uuid),
    Timestamp(OffsetDateTime),
}

impl SqlValue {
    pub fn as_param(&self) -> &dyn SqlParam {
        match self {
            Self::Text(value) => value,
            Self::Integer(value) => value,
            Self::Boolean(value) => value,
            Self::Uuid(value) => value,
            Self::Timestamp(value) => value,
        }
    }
}

impl From<&Scalar> for SqlValue {
    fn from(scalar: &Scalar) -> Self {
        match scalar {
            Scalar::Text(value) => Self::Text(value.clone()),
            Scalar::Integer(value) => Self::Integer(*value),
            Scalar::Boolean(value) => Self::Boolean(*value),
            Scalar::Uuid(value) => Self::Uuid(*value),
            Scalar::Timestamp(value) => Self::Timestamp(*value),
        }
    }
}

/// A WHERE clause (without the keyword) and the parameters its placeholders bind, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct WhereFragment {
    pub text: String,
    pub params: Vec<SqlValue>,
}

impl WhereFragment {
    pub fn params(&self) -> Vec<&dyn SqlParam> {
        self.params.iter().map(SqlValue::as_param).collect()
    }
}

struct Compiler<'a> {
    columns: &'a ColumnMap,
    params: Vec<SqlValue>,
    first_placeholder: usize,
}

impl Compiler<'_> {
    fn column(&self, field: &str) -> Result<String, UnmappedCriteriaField> {
        self.columns
            .iter()
            .find(|(name, _)| *name == field)
            .map(|(_, column)| identifier(column))
            .ok_or_else(|| UnmappedCriteriaField {
                field: field.to_owned(),
            })
    }

    fn join(
        &mut self,
        nodes: &[Criteria],
        separator: &str,
        empty: &str,
    ) -> Result<String, UnmappedCriteriaField> {
        let parts = nodes
            .iter()
            .map(|node| self.compile(node))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(match parts.as_slice() {
            [] => empty.to_owned(),
            [only] => only.clone(),
            _ => format!("({})", parts.join(separator)),
        })
    }

    fn compile(&mut self, node: &Criteria) -> Result<String, UnmappedCriteriaField> {
        match node {
            Criteria::And(nodes) => self.join(nodes, " AND ", "TRUE"),
            Criteria::Or(nodes) => self.join(nodes, " OR ", "FALSE"),
            Criteria::Not(inner) => Ok(format!("(NOT {})", self.compile(inner)?)),
            Criteria::IsNull { field } => Ok(format!("{} IS NULL", self.column(field)?)),
            Criteria::IsNotNull { field } => Ok(format!("{} IS NOT NULL", self.column(field)?)),
            Criteria::Eq { field, value } => {
                let column = self.column(field)?;
                self.params.push(SqlValue::from(value));
                let placeholder = self.first_placeholder + self.params.len() - 1;
                Ok(format!("{column} = ${placeholder}"))
            }
        }
    }
}

/// Compiles criteria into a WHERE fragment for a query the repository wrote, numbering its
/// placeholders from `first_placeholder` (1 when the fragment brings the only parameters).
pub fn criteria_to_where(
    criteria: &Criteria,
    columns: &ColumnMap,
    first_placeholder: usize,
) -> Result<WhereFragment, UnmappedCriteriaField> {
    let mut compiler = Compiler {
        columns,
        params: Vec::new(),
        first_placeholder,
    };
    let text = compiler.compile(criteria)?;
    Ok(WhereFragment {
        text,
        params: compiler.params,
    })
}
