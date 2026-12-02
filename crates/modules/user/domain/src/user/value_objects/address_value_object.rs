use serde::{Deserialize, Serialize};

/// A field outside its length bounds; the message reads like the TS schema's.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("InvalidAddress: {message}")]
pub struct InvalidAddress {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "AddressFields")]
pub struct AddressValueObject {
    country: String,
    street: String,
    postal_code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddressFields {
    country: String,
    street: String,
    postal_code: String,
}

impl TryFrom<AddressFields> for AddressValueObject {
    type Error = InvalidAddress;

    fn try_from(fields: AddressFields) -> Result<Self, Self::Error> {
        Self::new(fields.country, fields.street, fields.postal_code)
    }
}

/// Lengths count UTF-16 code units, as a JavaScript string's `length` does.
fn within(field: &str, value: &str, min: usize, max: usize) -> Result<(), InvalidAddress> {
    let length = value.encode_utf16().count();
    if length < min {
        return Err(InvalidAddress {
            message: format!("{field}: Expected a value with a length of at least {min}"),
        });
    }
    if length > max {
        return Err(InvalidAddress {
            message: format!("{field}: Expected a value with a length of at most {max}"),
        });
    }
    Ok(())
}

impl AddressValueObject {
    pub fn new(
        country: impl Into<String>,
        street: impl Into<String>,
        postal_code: impl Into<String>,
    ) -> Result<Self, InvalidAddress> {
        let (country, street, postal_code) = (country.into(), street.into(), postal_code.into());
        within("country", &country, 2, 50)?;
        within("street", &street, 2, 50)?;
        within("postalCode", &postal_code, 2, 10)?;
        Ok(Self {
            country,
            street,
            postal_code,
        })
    }

    pub fn country(&self) -> &str {
        &self.country
    }

    pub fn street(&self) -> &str {
        &self.street
    }

    pub fn postal_code(&self) -> &str {
        &self.postal_code
    }
}
