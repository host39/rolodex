use rolodex_domain::ContactError;
use rsauth::opaque;
use rsauth::vault::VaultError;

use crate::device::DeviceError;

/// Why something did not work, in words for the person.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ClientError {
    /// No answer. Worth another try later.
    #[error("Rolodex Cannot Reach the Server. Check the Connection and Try Again.")]
    Unreachable,
    /// The session has ended. The person has to sign in again.
    #[error("Your Session Has Ended. Sign In Again.")]
    SignedOut,
    /// This device does not have the current key.
    #[error("Unlock Your Contacts First")]
    Locked,
    /// Only the password proves that this is the owner of the account.
    #[error("Enter Your Password Again")]
    PasswordNeeded,
    /// The server said no.
    #[error("{reason}")]
    Refused { code: String, reason: String },
    #[error("The Server Sent Something That This App Does Not Understand. Update Both.")]
    NotUnderstood,
    #[error(transparent)]
    Contact(#[from] ContactError),
    #[error("{reason}")]
    Vault { code: &'static str, reason: String },
    #[error("This Device Could Not Read or Store Its Copy of the Contacts: {0}")]
    Device(String),
}

pub(crate) type Outcome<T> = Result<T, ClientError>;

impl ClientError {
    /// For the program. The words can change.
    pub fn code(&self) -> &str {
        match self {
            Self::Unreachable => "UNREACHABLE",
            Self::SignedOut => "SIGNED_OUT",
            Self::Locked => "LOCKED",
            Self::PasswordNeeded => "PASSWORD_NEEDED",
            Self::Refused { code, .. } => code,
            Self::NotUnderstood => "NOT_UNDERSTOOD",
            Self::Contact(ContactError::Invalid(_)) => "INVALID",
            Self::Contact(ContactError::Missing) => "MISSING",
            Self::Contact(ContactError::Stale) => "STALE",
            Self::Vault { code, .. } => code,
            Self::Device(_) => "DEVICE",
        }
    }

    pub(crate) fn has_code(&self, code: &str) -> bool {
        self.code() == code
    }
}

impl From<DeviceError> for ClientError {
    fn from(DeviceError(reason): DeviceError) -> Self {
        Self::Device(reason)
    }
}

impl From<VaultError> for ClientError {
    fn from(error: VaultError) -> Self {
        let (code, reason) = match &error {
            VaultError::WrongSecret => ("WRONG_SECRET", "That Does Not Unlock Your Contacts"),
            VaultError::StalePassword => (
                "WRONG_SECRET",
                "Your Password Changed Since. Unlock With Your Recovery Key or Another Way.",
            ),
            VaultError::RecoveryTypo => (
                "WRONG_SECRET",
                "The Recovery Key Has a Typo. Check It and Try Again.",
            ),
            VaultError::WeakPassphrase(_) => (
                "WEAK_PASSPHRASE",
                "Use a Passphrase With at Least 12 Characters",
            ),
            VaultError::NoPrf => (
                "NO_PRF",
                "This Security Key or Browser Cannot Unlock Contacts. Try Another One.",
            ),
            VaultError::Seal | VaultError::Rollback | VaultError::Unproven => {
                return Self::Vault {
                    code: "UNTRUSTED",
                    reason: error.to_string(),
                };
            }
            _ => {
                return Self::Vault {
                    code: "ENCRYPTION_FAILED",
                    reason: error.to_string(),
                };
            }
        };
        Self::Vault {
            code,
            reason: reason.to_owned(),
        }
    }
}

impl From<opaque::ClientError> for ClientError {
    fn from(error: opaque::ClientError) -> Self {
        let (code, reason) = match error {
            opaque::ClientError::Rejected => (
                "INVALID_CREDENTIALS",
                "The Username or the Password Is Wrong".to_owned(),
            ),
            opaque::ClientError::Password(error) => ("WEAK_PASSWORD", error.public_message()),
            _ => return Self::NotUnderstood,
        };
        Self::Refused {
            code: code.to_owned(),
            reason,
        }
    }
}
