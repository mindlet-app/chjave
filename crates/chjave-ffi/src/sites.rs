//! Filling the page of a site: AutoFill on the iPhone. The rule is the one
//! of the browsers on the Mac, see `chjave_core::offer`.

use std::sync::Arc;

use chjave_core::clock::now;
use chjave_core::offer::{self, Fit, Offer, Refusal};
use chjave_core::site::{Address, Page, Refused};
use chjave_core::usage::Usage;

use crate::{Entry, Result, SecretData, Vault};

/// What asks for a password: a site, or an app, for which iOS names every
/// site it checked to belong to it. An entry of any of them is right.
#[derive(uniffi::Object)]
pub struct Site {
    pages: Vec<Page>,
}

/// Why a page gets nothing, whatever the entry.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SiteRefused {
    #[error("this is not the address of a site")]
    Malformed,
    /// `http://`: what is typed there can be read on the way.
    #[error("the connection to this site is not encrypted")]
    Insecure,
}

#[uniffi::export]
impl Site {
    /// Reads what iOS names, the most precise first: the address of a page,
    /// or domains. One that cannot be read safely refuses the whole: the
    /// others could say of a page that it is encrypted when it is not.
    #[uniffi::constructor]
    pub fn new(identifiers: Vec<String>) -> std::result::Result<Arc<Self>, SiteRefused> {
        if identifiers.is_empty() {
            return Err(SiteRefused::Malformed);
        }
        let pages = identifiers
            .iter()
            .map(|identifier| Page::asking(identifier))
            .collect::<std::result::Result<_, _>>();
        match pages {
            Ok(pages) => Ok(Arc::new(Self { pages })),
            Err(Refused::Malformed) => Err(SiteRefused::Malformed),
            Err(Refused::Insecure) => Err(SiteRefused::Insecure),
        }
    }

    /// "gist.github.com".
    pub fn host(&self) -> String {
        self.pages[0].host()
    }
}

/// Whether an entry belongs to the site, without decrypting it.
#[derive(uniffi::Enum)]
pub enum SiteFit {
    Here,
    /// No address is known: it may be this site or another.
    Unknown,
    Elsewhere,
}

/// An entry to offer to a site.
#[derive(uniffi::Record)]
pub struct SiteOffer {
    pub entry: Entry,
    pub fit: SiteFit,
    /// The site it is known to be for.
    pub address: Option<String>,
}

/// What an entry gives to a site.
#[derive(uniffi::Enum)]
pub enum SiteAnswer {
    Allowed {
        secret: SecretData,
    },
    /// The entry says it is for this other site: nothing changes that.
    OtherSite {
        address: String,
    },
    /// Nothing says which site it is for: ask the person first.
    NoAddress,
}

/// An entry whose site is known: what iOS shows above the keyboard. No
/// secret, and no username, which only the decrypted entry has.
#[derive(uniffi::Record)]
pub struct SiteIdentity {
    pub path: String,
    /// "github.com", or "localhost:3000".
    pub address: String,
    pub has_otp: bool,
}

#[uniffi::export]
impl Vault {
    /// The entries of the site, the nearest address first. Decrypts nothing.
    pub fn site_offers(&self, site: Arc<Site>) -> Result<Vec<SiteOffer>> {
        let entries = self.store.entries()?;
        let usage = self.usage();
        let mut offers: Vec<Offer> = Vec::new();
        for page in &site.pages {
            for offer in offer::matching(&entries, &usage, page, now()) {
                if !offers.iter().any(|known| known.entry == offer.entry) {
                    offers.push(offer);
                }
            }
        }
        Ok(site_list(offers, &usage))
    }

    /// The entries of any site found by `query`, those of this one first and
    /// those that would be refused last. Decrypts nothing.
    pub fn search_offers(&self, site: Arc<Site>, query: String) -> Result<Vec<SiteOffer>> {
        let entries = self.store.entries()?;
        let usage = self.usage();
        let mut offers = offer::found(&entries, &usage, &site.pages[0], &query, now());
        for page in &site.pages[1..] {
            for other in offer::found(&entries, &usage, page, &query, now()) {
                if let Some(offer) = offers.iter_mut().find(|offer| offer.entry == other.entry) {
                    offer.fit = offer.fit.min(other.fit);
                }
            }
        }
        offers.sort_by_key(|offer| offer.fit);
        Ok(site_list(offers, &usage))
    }

    /// Decrypts `path` for the site. The address is read again in the entry:
    /// what the list said may be old. `without_address`: the person was told
    /// that the entry has none, and wants it all the same.
    pub fn read_for_site(
        &self,
        path: String,
        site: Arc<Site>,
        without_address: bool,
    ) -> Result<SiteAnswer> {
        let secret = self.store.read(&path)?;
        // Learned either way: next time, the right site finds it.
        self.remember(|usage| usage.learn(&path, &secret));
        let address = Address::of_secret(&path, &secret);
        let mut answer = Ok(());
        for page in &site.pages {
            answer = offer::check(address.as_ref(), page, without_address);
            if answer.is_ok() {
                break;
            }
        }
        Ok(match answer {
            Ok(()) => {
                self.mark_used(path);
                SiteAnswer::Allowed {
                    secret: SecretData::from(&secret),
                }
            }
            Err(Refusal::OtherSite(address)) => SiteAnswer::OtherSite { address },
            Err(Refusal::NoAddress) => SiteAnswer::NoAddress,
        })
    }

    /// Every entry whose site is known. Decrypts nothing.
    pub fn site_identities(&self) -> Result<Vec<SiteIdentity>> {
        let usage = self.usage();
        Ok(self
            .store
            .entries()?
            .into_iter()
            .filter_map(|entry| {
                let record = usage.record(&entry.path);
                let address = offer::known_address(&entry.path, record)?;
                Some(SiteIdentity {
                    has_otp: record.and_then(|record| record.has_otp).unwrap_or(false),
                    address: address.to_string(),
                    path: entry.path,
                })
            })
            .collect())
    }

    /// Decrypts the entries never opened here, and those of `changed`, to
    /// note what lists and AutoFill need: their site, whether they have a
    /// code. The keys must be open. Returns how many were learned; one that
    /// this key does not open is left out.
    pub fn learn(&self, changed: Vec<String>) -> Result<u32> {
        let usage = self.usage();
        let wanted: Vec<String> = self
            .store
            .entries()?
            .into_iter()
            .map(|entry| entry.path)
            .filter(|path| {
                let is_known = usage
                    .record(path)
                    .is_some_and(|record| record.has_otp.is_some() && record.site.is_some());
                !is_known || changed.contains(path)
            })
            .collect();
        let mut count = 0;
        // A few at a time: little is open in memory at once, and the usage
        // file is not written for each entry.
        for paths in wanted.chunks(16) {
            let secrets: Vec<_> = paths
                .iter()
                .filter_map(|path| Some((path, self.store.read(path).ok()?)))
                .collect();
            if secrets.is_empty() {
                continue;
            }
            count += secrets.len() as u32;
            self.remember(|usage| {
                for (path, secret) in &secrets {
                    usage.learn(path, secret);
                }
            });
        }
        Ok(count)
    }
}

fn site_list(offers: Vec<Offer>, usage: &Usage) -> Vec<SiteOffer> {
    offers
        .into_iter()
        .map(|offer| SiteOffer {
            entry: Entry::annotated(offer.entry, usage),
            fit: match offer.fit {
                Fit::Here => SiteFit::Here,
                Fit::Unknown => SiteFit::Unknown,
                Fit::Elsewhere => SiteFit::Elsewhere,
            },
            address: offer.address,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(identifiers: &[&str]) -> std::result::Result<Arc<Site>, SiteRefused> {
        Site::new(identifiers.iter().map(|text| (*text).into()).collect())
    }

    #[test]
    fn one_unsafe_address_refuses_the_whole() {
        assert_eq!(
            site(&["https://a.example/login", "a.example"])
                .unwrap()
                .host(),
            "a.example"
        );
        // The domain beside it would make the page look encrypted.
        assert!(matches!(
            site(&["http://a.example/login", "a.example"]),
            Err(SiteRefused::Insecure)
        ));
        assert!(matches!(site(&[]), Err(SiteRefused::Malformed)));
        assert!(matches!(
            site(&["a.example", "file:///etc"]),
            Err(SiteRefused::Malformed)
        ));
    }
}
