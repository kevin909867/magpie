//! Sources 351 to 358: Google and Microsoft ecosystem connectors.
//!
//! The authenticated connectors deliberately accept operator supplied session
//! material through environment variables. Magpie never performs a login, never
//! stores cookies in the database, and never logs the values.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        351,
        "s351",
        "351 Google GAIA ID / Gmail Pivot",
        "Atlas K: Ecosystems",
        "Resolves an email or 21 digit GAIA ID through the GHunt People API pattern. Set MAGPIE_GOOGLE_COOKIE, MAGPIE_GOOGLE_KEY and optionally MAGPIE_GOOGLE_AUTHORIZATION.",
        &["email", "keyword"],
        get(
            "https://people-pa.clients6.google.com/v2/people/lookup?key={key}&id={q}&type=EMAIL&matchType=EXACT&requestMask.includeField.paths=person.metadata&requestMask.includeField.paths=person.name&requestMask.includeField.paths=person.photo&requestMask.includeField.paths=person.email&requestMask.includeContainer=PROFILE",
            Format::Json
        ),
        Auth::google_session()
    ),
    src!(
        352,
        "s352",
        "352 Google Drive Public Owner Metadata",
        "Atlas K: Ecosystems",
        "Reads owner, creation and modification metadata from a public Drive file ID. Set MAGPIE_GOOGLE_KEY.",
        &["url"],
        get(
            "https://www.googleapis.com/drive/v3/files/{drive_id}?fields=id,name,mimeType,owners,createdTime,modifiedTime&key={key}",
            Format::Json
        ),
        Auth::query("MAGPIE_GOOGLE_KEY")
    ),
    src!(
        353,
        "s353",
        "353 Google Maps Contributor Graph",
        "Atlas K: Ecosystems",
        "Public Google Maps contributor reviews and photos. Supply a 21 digit GAIA ID or contributor URL.",
        &["keyword", "url"],
        get(
            "https://www.google.com/maps/contrib/{contributor}/reviews",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        354,
        "s354",
        "354 Google Workspace Domain Check",
        "Atlas K: Ecosystems",
        "Checks MX records for Google Workspace and reports the mail provider.",
        &["domain", "organization"],
        local(LocalCheck::WorkspaceCheck, "https://workspace.google.com/"),
        Auth::none()
    ),
    src!(
        355,
        "s355",
        "355 Microsoft Entra Tenant Discovery",
        "Atlas K: Ecosystems",
        "Reads the public OpenID configuration and getuserrealm response for tenant ID, namespace type and federation endpoint.",
        &["domain", "organization"],
        local(
            LocalCheck::EntraDiscovery,
            "https://login.microsoftonline.com/"
        ),
        Auth::none()
    ),
    src!(
        356,
        "s356",
        "356 Microsoft Account Realm Validator",
        "Atlas K: Ecosystems",
        "Queries the Microsoft login discovery endpoint once per search to check whether an email exists and whether it is managed or federated.",
        &["email"],
        post_with_headers(
            "https://login.microsoftonline.com/common/GetCredentialType",
            "{\"Username\":\"{raw}\",\"isOtherIdpSupported\":true,\"checkPhones\":false,\"isRemoteNGCSupported\":true,\"isCookieBannerShown\":false,\"isFidoSupported\":false,\"originalRequest\":\"\",\"country\":\"AU\",\"forceotclogin\":false,\"isExternalFederationDisallowed\":false,\"isRemoteConnectSupported\":false,\"federationFlags\":0}",
            &[
                ("Origin", "https://login.microsoftonline.com"),
                ("Referer", "https://login.microsoftonline.com/"),
            ]
        ),
        Auth::none()
    ),
    src!(
        357,
        "s357",
        "357 Microsoft Teams External Directory",
        "Atlas K: Ecosystems",
        "Queries Microsoft Graph for a user when an authorized M365 token is configured. Set MAGPIE_TEAMS_TOKEN.",
        &["email"],
        get(
            "https://graph.microsoft.com/v1.0/users/{q}?$select=displayName,id,mail,userPrincipalName",
            Format::Json
        ),
        Auth::teams_session()
    ),
    src!(
        358,
        "s358",
        "358 Public Azure Blob Enumeration",
        "Atlas K: Ecosystems",
        "Checks a small set of public Azure storage account naming permutations for readable container listings.",
        &["organization", "domain"],
        local(LocalCheck::AzureBlob, "https://azure.microsoft.com/"),
        Auth::none()
    ),
];
