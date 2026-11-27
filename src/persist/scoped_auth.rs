//! Persist shapes and whole variable references, never literal auth secret values.
use super::SavedAuth;
use crate::domain::{
    ApiKeyPlacement, Auth, AuthKind, ScopedAuth, valid_variable_name, variable_reference,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SavedScopedAuth {
    pub project: SavedAuth,
    pub collections: BTreeMap<String, SavedAuth>,
}
impl SavedAuth {
    pub fn from_auth(auth: &Auth) -> Self {
        let mut saved = Self {
            kind: auth.kind().key().into(),
            ..Default::default()
        };
        match auth {
            Auth::None => {}
            Auth::Basic { username, password } => {
                saved.username = username.clone();
                saved.password_variable = variable_reference(password).map(str::to_owned);
            }
            Auth::Bearer { token } => {
                saved.token_variable = variable_reference(token).map(str::to_owned)
            }
            Auth::ApiKey {
                name,
                value,
                placement,
            } => {
                saved.key_name = name.clone();
                saved.key_placement = placement.key().into();
                saved.key_value_variable = variable_reference(value).map(str::to_owned);
            }
        }
        saved
    }
    pub fn to_auth(&self) -> Auth {
        let value = |name: &Option<String>| {
            name.as_deref()
                .filter(|n| valid_variable_name(n))
                .map(|n| format!("{{{{{n}}}}}"))
                .unwrap_or_default()
        };
        match AuthKind::from_key(&self.kind) {
            AuthKind::None => Auth::None,
            AuthKind::Basic => Auth::Basic {
                username: self.username.clone(),
                password: value(&self.password_variable),
            },
            AuthKind::Bearer => Auth::Bearer {
                token: value(&self.token_variable),
            },
            AuthKind::ApiKey => Auth::ApiKey {
                name: self.key_name.clone(),
                value: value(&self.key_value_variable),
                placement: ApiKeyPlacement::from_key(&self.key_placement),
            },
        }
    }
    pub(super) fn safe(&self) -> Self {
        let mut saved = self.clone();
        for name in [
            &mut saved.password_variable,
            &mut saved.token_variable,
            &mut saved.key_value_variable,
        ] {
            if name.as_ref().is_some_and(|n| !valid_variable_name(n)) {
                *name = None;
            }
        }
        saved
    }
}
impl SavedScopedAuth {
    pub fn from_runtime(auth: &ScopedAuth) -> Self {
        Self {
            project: SavedAuth::from_auth(&auth.project),
            collections: auth
                .collections
                .iter()
                .map(|(id, a)| (id.clone(), SavedAuth::from_auth(a)))
                .collect(),
        }
    }
    pub fn to_runtime(&self) -> ScopedAuth {
        ScopedAuth {
            project: self.project.to_auth(),
            collections: self
                .collections
                .iter()
                .map(|(id, a)| (id.clone(), a.to_auth()))
                .collect(),
        }
    }
    pub(super) fn redacted(&self) -> Self {
        Self {
            project: self.project.safe(),
            collections: self
                .collections
                .iter()
                .map(|(id, a)| (id.clone(), a.safe()))
                .collect(),
        }
    }
}
