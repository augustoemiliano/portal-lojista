//! Brands, products and versioned rate tables.

use time::Date;

use crate::{Bp, Cents, DomainError, Result};

/// Contract `Brand`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Brand {
    Visa,
    Mastercard,
    Elo,
    Hipercard,
    Pix,
}

impl Brand {
    /// The rate column of a card brand; `None` for pix.
    pub const fn group(self) -> Option<BrandGroup> {
        match self {
            Self::Visa | Self::Mastercard => Some(BrandGroup::VisaMastercard),
            Self::Elo | Self::Hipercard => Some(BrandGroup::EloHipercard),
            Self::Pix => None,
        }
    }
}

/// Contract `BrandGroup`: the two rate columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrandGroup {
    VisaMastercard,
    EloHipercard,
}

/// Contract `PaymentMethod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaymentMethod {
    Credit,
    Debit,
    Pix,
}

/// Contract `Product`: the rate row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Product {
    Debit,
    CreditOneShot,
    Credit2To6,
    Credit7To12,
    Pix,
}

/// Contract `Settlement`: when money lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Settlement {
    Instant,
    NextBusinessDay,
    In30Days,
    InstallmentEvery30Days,
}

impl Product {
    /// Picks the rate row for a sale. Credit picks it by installment count (1, 2-6, 7-12).
    pub fn for_sale(brand: Brand, method: PaymentMethod, installment_count: u32) -> Result<Self> {
        if (brand == Brand::Pix) != (method == PaymentMethod::Pix) {
            return Err(DomainError::BrandMethodMismatch);
        }
        match (method, installment_count) {
            (PaymentMethod::Pix, 1) => Ok(Self::Pix),
            (PaymentMethod::Debit, 1) => Ok(Self::Debit),
            (PaymentMethod::Credit, 1) => Ok(Self::CreditOneShot),
            (PaymentMethod::Credit, 2..=6) => Ok(Self::Credit2To6),
            (PaymentMethod::Credit, 7..=12) => Ok(Self::Credit7To12),
            _ => Err(DomainError::InvalidInstallmentCount {
                method,
                count: installment_count,
            }),
        }
    }

    pub const fn settlement(self) -> Settlement {
        match self {
            Self::Pix => Settlement::Instant,
            Self::Debit => Settlement::NextBusinessDay,
            Self::CreditOneShot => Settlement::In30Days,
            Self::Credit2To6 | Self::Credit7To12 => Settlement::InstallmentEvery30Days,
        }
    }
}

/// Contract `BrandPair`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandPair {
    pub visa_mastercard: Bp,
    pub elo_hipercard: Bp,
}

impl BrandPair {
    pub const fn get(self, group: BrandGroup) -> Bp {
        match group {
            BrandGroup::VisaMastercard => self.visa_mastercard,
            BrandGroup::EloHipercard => self.elo_hipercard,
        }
    }
}

/// Contract `RateSet`. `anticipation_monthly` prices anticipations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateSet {
    pub debit: BrandPair,
    pub credit_one_shot: BrandPair,
    pub credit_2_to_6: BrandPair,
    pub credit_7_to_12: BrandPair,
    pub pix: Bp,
    pub anticipation_monthly: Bp,
}

impl RateSet {
    pub const MIN_BP: u32 = 1;
    pub const MAX_BP: u32 = 2000;

    /// Every rate must be within 1..=2000 bp.
    pub fn validate(&self) -> Result<()> {
        let pairs = [
            self.debit,
            self.credit_one_shot,
            self.credit_2_to_6,
            self.credit_7_to_12,
        ];
        let all = pairs
            .iter()
            .flat_map(|p| [p.visa_mastercard, p.elo_hipercard])
            .chain([self.pix, self.anticipation_monthly]);
        for bp in all {
            if !(Self::MIN_BP..=Self::MAX_BP).contains(&bp.get()) {
                return Err(DomainError::RateOutOfRange(bp.get()));
            }
        }
        Ok(())
    }

    /// The rate for a product; card products need the brand group, pix ignores it.
    pub fn fee_bp(&self, product: Product, group: Option<BrandGroup>) -> Result<Bp> {
        let pair = match product {
            Product::Pix => return Ok(self.pix),
            Product::Debit => self.debit,
            Product::CreditOneShot => self.credit_one_shot,
            Product::Credit2To6 => self.credit_2_to_6,
            Product::Credit7To12 => self.credit_7_to_12,
        };
        group
            .map(|g| pair.get(g))
            .ok_or(DomainError::BrandGroupRequired)
    }
}

/// Fee and net of a gross amount at one rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pricing {
    pub fee_bp: Bp,
    pub fee: Cents,
    pub net: Cents,
}

impl Pricing {
    /// Contract rounding rule: `fee = round_half_up(gross * bp / 10000)`, `net = gross - fee`.
    pub fn of(gross: Cents, fee_bp: Bp) -> Result<Self> {
        if gross <= Cents::ZERO {
            return Err(DomainError::NonPositiveAmount);
        }
        let fee = gross.apply_bp(fee_bp)?;
        let net = gross.checked_sub(fee)?;
        Ok(Self { fee_bp, fee, net })
    }
}

/// One version of a rate table, in force from `effective_from` until the next version starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateTableVersion {
    pub id: String,
    pub effective_from: Date,
    pub rates: RateSet,
}

/// The "how much do I receive" calculator (`GET /v1/rates/quote`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub gross: Cents,
    pub product: Product,
    pub pricing: Pricing,
    pub settlement: Settlement,
    pub rate_table_version_id: String,
}

impl RateTableVersion {
    pub fn quote(
        &self,
        gross: Cents,
        product: Product,
        group: Option<BrandGroup>,
    ) -> Result<Quote> {
        let pricing = Pricing::of(gross, self.rates.fee_bp(product, group)?)?;
        Ok(Quote {
            gross,
            product,
            pricing,
            settlement: product.settlement(),
            rate_table_version_id: self.id.clone(),
        })
    }
}

/// A named rate table with its versions, kept in ascending `effective_from` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateTable {
    pub id: String,
    pub name: String,
    versions: Vec<RateTableVersion>,
}

impl RateTable {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            versions: Vec::new(),
        }
    }

    /// Adds a version. Its rates must be valid and no other version may start the same day.
    pub fn add_version(&mut self, version: RateTableVersion) -> Result<()> {
        version.rates.validate()?;
        match self
            .versions
            .binary_search_by_key(&version.effective_from, |v| v.effective_from)
        {
            Ok(_) => Err(DomainError::DuplicateEffectiveFrom(version.effective_from)),
            Err(at) => {
                self.versions.insert(at, version);
                Ok(())
            }
        }
    }

    /// Versions in ascending `effective_from` order.
    pub fn versions(&self) -> &[RateTableVersion] {
        &self.versions
    }

    /// The version in force on `date`: the latest one that started on or before it.
    pub fn version_at(&self, date: Date) -> Result<&RateTableVersion> {
        let started = self.versions.partition_point(|v| v.effective_from <= date);
        started
            .checked_sub(1)
            .and_then(|i| self.versions.get(i))
            .ok_or(DomainError::NoVersionInForce(date))
    }

    /// Last day (inclusive) a version is in force: the day before the next one starts.
    /// `None` while it is open-ended or when `version_id` is not in this table.
    pub fn effective_to(&self, version_id: &str) -> Option<Date> {
        let i = self.versions.iter().position(|v| v.id == version_id)?;
        let next = self.versions.get(i.checked_add(1)?)?;
        next.effective_from.previous_day()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_follows_method_and_installment_count() {
        use PaymentMethod::{Credit, Debit, Pix};
        let ok = |b, m, n| Product::for_sale(b, m, n);
        assert_eq!(ok(Brand::Visa, Credit, 1), Ok(Product::CreditOneShot));
        assert_eq!(ok(Brand::Visa, Credit, 2), Ok(Product::Credit2To6));
        assert_eq!(ok(Brand::Visa, Credit, 6), Ok(Product::Credit2To6));
        assert_eq!(ok(Brand::Elo, Credit, 7), Ok(Product::Credit7To12));
        assert_eq!(ok(Brand::Elo, Credit, 12), Ok(Product::Credit7To12));
        assert_eq!(ok(Brand::Hipercard, Debit, 1), Ok(Product::Debit));
        assert_eq!(ok(Brand::Pix, Pix, 1), Ok(Product::Pix));
        for (method, count) in [(Credit, 0), (Credit, 13), (Debit, 2), (Pix, 2)] {
            let brand = if method == Pix {
                Brand::Pix
            } else {
                Brand::Visa
            };
            assert_eq!(
                ok(brand, method, count),
                Err(DomainError::InvalidInstallmentCount { method, count })
            );
        }
        assert_eq!(
            ok(Brand::Pix, Credit, 1),
            Err(DomainError::BrandMethodMismatch)
        );
        assert_eq!(
            ok(Brand::Visa, Pix, 1),
            Err(DomainError::BrandMethodMismatch)
        );
    }

    #[test]
    fn card_rate_needs_a_brand_group() {
        let pair = BrandPair {
            visa_mastercard: Bp::new(100),
            elo_hipercard: Bp::new(200),
        };
        let mut rates = RateSet {
            debit: pair,
            credit_one_shot: pair,
            credit_2_to_6: pair,
            credit_7_to_12: pair,
            pix: Bp::new(50),
            anticipation_monthly: Bp::new(199),
        };
        assert_eq!(
            rates.fee_bp(Product::Debit, None),
            Err(DomainError::BrandGroupRequired)
        );
        assert_eq!(rates.fee_bp(Product::Pix, None), Ok(Bp::new(50)));
        assert_eq!(
            rates.fee_bp(Product::Debit, Some(BrandGroup::EloHipercard)),
            Ok(Bp::new(200))
        );
        assert_eq!(rates.validate(), Ok(()));
        rates.anticipation_monthly = Bp::new(2001);
        assert_eq!(rates.validate(), Err(DomainError::RateOutOfRange(2001)));
        rates.anticipation_monthly = Bp::new(0);
        assert_eq!(rates.validate(), Err(DomainError::RateOutOfRange(0)));
    }
}
