//! Sources 016 to 045: social, video, feeds and platform profiles.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        16,
        "s016",
        "016 X / Twitter Search",
        "Atlas B: Social",
        "X search requires a session or API access. Opens the public search page for the query.",
        SOCIAL_KINDS,
        link("https://x.com/search?q={q}&f=live"),
        Auth::none()
    ),
    src!(
        17,
        "s017",
        "017 Instagram Profiles",
        "Atlas B: Social",
        "Instagram profile page. Automated profile data requires a session.",
        USER_KINDS,
        link("https://www.instagram.com/{username}/"),
        Auth::none()
    ),
    src!(
        18,
        "s018",
        "018 Telegram Public Channels",
        "Atlas B: Social",
        "Public Telegram channel preview, including recent posts when the channel is public.",
        USER_KINDS,
        get("https://t.me/s/{username}", Format::Html),
        Auth::none()
    ),
    src!(
        19,
        "s019",
        "019 Reddit Search",
        "Atlas B: Social",
        "Reddit submission and comment search through the public JSON endpoint.",
        &["username", "name", "keyword"],
        get(
            "https://www.reddit.com/search.json?q={q}&limit=25&sort=relevance",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        20,
        "s020",
        "020 YouTube Search",
        "Atlas B: Social",
        "YouTube search results for channels and videos.",
        &["username", "name", "keyword", "organization"],
        get(
            "https://www.youtube.com/results?search_query={q}",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        21,
        "s021",
        "021 TikTok Profiles",
        "Atlas B: Social",
        "TikTok profile page. Automated metadata requires a session.",
        USER_KINDS,
        link("https://www.tiktok.com/@{username}"),
        Auth::none()
    ),
    src!(
        22,
        "s022",
        "022 GitHub User Profiles",
        "Atlas B: Social",
        "GitHub account profile, company, location, bio and public repository counts.",
        USER_KINDS,
        get("https://api.github.com/users/{username}", Format::Json),
        Auth::none()
    ),
    src!(
        23,
        "s023",
        "023 LinkedIn Public Profiles",
        "Atlas B: Social",
        "LinkedIn search page. Profiles are session gated and not scraped anonymously.",
        &["name", "organization", "keyword"],
        link("https://www.linkedin.com/search/results/all/?keywords={q}"),
        Auth::none()
    ),
    src!(
        24,
        "s024",
        "024 Mastodon Search",
        "Atlas B: Social",
        "Mastodon.social account search through the public API.",
        USER_KINDS,
        get(
            "https://mastodon.social/api/v2/search?q={q}&type=accounts&limit=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        25,
        "s025",
        "025 Bluesky Profiles",
        "Atlas B: Social",
        "Bluesky actor search through the public AT Protocol AppView.",
        USER_KINDS,
        get(
            "https://public.api.bsky.app/xrpc/app.bsky.actor.searchActors?q={q}&limit=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        26,
        "s026",
        "026 Pinterest Boards",
        "Atlas B: Social",
        "Pinterest search page for public boards, pins and profiles.",
        USER_KINDS,
        link("https://www.pinterest.com/search/pins/?q={q}"),
        Auth::none()
    ),
    src!(
        27,
        "s027",
        "027 Flickr Photos and Geotags",
        "Atlas B: Social",
        "Flickr public photo feed for a tag or search term.",
        &["keyword", "username", "place"],
        get(
            "https://www.flickr.com/services/feeds/photos_public.gne?tags={q}&format=json&nojsoncallback=1",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        28,
        "s028",
        "028 Imgur Galleries",
        "Atlas B: Social",
        "Imgur gallery search. A client ID is required for the API.",
        &["keyword", "username"],
        link("https://imgur.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        29,
        "s029",
        "029 Tumblr Blogs",
        "Atlas B: Social",
        "Tumblr search for public blogs and posts.",
        &["username", "keyword", "name"],
        get("https://www.tumblr.com/search/{q}", Format::Html),
        Auth::none()
    ),
    src!(
        30,
        "s030",
        "030 Vimeo Search",
        "Atlas B: Social",
        "Vimeo video and channel search.",
        &["keyword", "username", "name"],
        get("https://vimeo.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        31,
        "s031",
        "031 SoundCloud Search",
        "Atlas B: Social",
        "SoundCloud track and profile search.",
        &["keyword", "username", "name"],
        get("https://soundcloud.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        32,
        "s032",
        "032 Twitch Search",
        "Atlas B: Social",
        "Twitch channel and category search.",
        &["keyword", "username", "name"],
        get("https://www.twitch.tv/search?term={q}", Format::Html),
        Auth::none()
    ),
    src!(
        33,
        "s033",
        "033 Steam Profiles",
        "Atlas B: Social",
        "Steam community profile XML, including real name, location and avatar.",
        USER_KINDS,
        get("https://steamcommunity.com/id/{username}?xml=1", Format::Xml),
        Auth::none()
    ),
    src!(
        34,
        "s034",
        "034 Keybase Proofs",
        "Atlas B: Social",
        "Keybase public profile and proof chain.",
        USER_KINDS,
        get("https://keybase.io/{username}", Format::Html),
        Auth::none()
    ),
    src!(
        35,
        "s035",
        "035 Stack Exchange Users",
        "Atlas B: Social",
        "Stack Exchange user search with reputation and profile links.",
        USER_KINDS,
        get(
            "https://api.stackexchange.com/2.3/users?order=desc&sort=reputation&inname={q}&site=stackoverflow&pagesize=10",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        36,
        "s036",
        "036 Quora Search",
        "Atlas B: Social",
        "Quora question, answer and profile search.",
        &["keyword", "name"],
        link("https://www.quora.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        37,
        "s037",
        "037 Medium Publications",
        "Atlas B: Social",
        "Medium search for authors, publications and posts.",
        &["keyword", "name", "username"],
        get("https://medium.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        38,
        "s038",
        "038 Substack Newsletters",
        "Atlas B: Social",
        "Substack publication and post search.",
        &["keyword", "name", "organization"],
        get("https://substack.com/search/{q}", Format::Html),
        Auth::none()
    ),
    src!(
        39,
        "s039",
        "039 Hacker News Stories and Users",
        "Atlas B: Social",
        "Hacker News full text search through the Algolia API.",
        &["keyword", "username", "name", "organization"],
        get(
            "https://hn.algolia.com/api/v1/search?query={q}&hitsPerPage=20",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        40,
        "s040",
        "040 4chan Imageboards",
        "Atlas B: Social",
        "4chan archive and imageboard thread search.",
        &["keyword", "username"],
        link("https://find.4chan.org/?q={q}"),
        Auth::none()
    ),
    src!(
        41,
        "s041",
        "041 Dailymotion Video Feeds",
        "Atlas B: Social",
        "Dailymotion video search through the public API.",
        &["keyword", "username", "name"],
        get(
            "https://api.dailymotion.com/videos?search={q}&limit=20&fields=id,title,url,owner,created_time",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        42,
        "s042",
        "042 DeviantArt Artists",
        "Atlas B: Social",
        "DeviantArt artist and gallery search. Full metadata uses OAuth.",
        &["username", "keyword", "name"],
        link("https://www.deviantart.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        43,
        "s043",
        "043 ArtStation Portfolios",
        "Atlas B: Social",
        "ArtStation portfolio and creator search.",
        &["username", "keyword", "name"],
        get("https://www.artstation.com/search?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        44,
        "s044",
        "044 Rumble and BitChute",
        "Atlas B: Social",
        "Rumble video search. BitChute can be reached through the same manual page.",
        &["keyword", "username"],
        get("https://rumble.com/search/video?q={q}", Format::Html),
        Auth::none()
    ),
    src!(
        45,
        "s045",
        "045 Cross-Platform Username Sweep",
        "Atlas B: Social",
        "Generates cross-platform username variants. The core username providers run alongside it for full account checks.",
        USER_KINDS,
        local(
            LocalCheck::UsernameVariants,
            "https://github.com/sherlock-project/sherlock"
        ),
        Auth::none()
    ),
];
