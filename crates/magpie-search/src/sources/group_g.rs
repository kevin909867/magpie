//! Sources 151 to 190: messaging, gaming, audio, community and publishing.

use super::*;

pub const SOURCES: &[SourceDef] = &[
    src!(
        151,
        "s151",
        "151 Discord Public Servers",
        "Atlas G: Communities",
        "Discord public server discovery and invite metadata.",
        &["keyword", "username"],
        link("https://discord.com/servers?query={q}"),
        Auth::none()
    ),
    src!(
        152,
        "s152",
        "152 Slack Public Workspaces",
        "Atlas G: Communities",
        "Slack workspace directory search.",
        &["organization", "domain", "keyword"],
        link("https://slack.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        153,
        "s153",
        "153 WhatsApp Business Links",
        "Atlas G: Communities",
        "WhatsApp click-to-chat and business link metadata probe.",
        &["phone", "organization"],
        link("https://wa.me/{phone}"),
        Auth::none()
    ),
    src!(
        154,
        "s154",
        "154 Signal, Matrix and XMPP Directories",
        "Atlas G: Communities",
        "Public Matrix room directory and XMPP directory search.",
        &["username", "keyword", "organization"],
        link("https://matrix.to/#/#{q}:matrix.org"),
        Auth::none()
    ),
    src!(
        155,
        "s155",
        "155 Nostr Relays and Notes",
        "Atlas G: Communities",
        "Nostr public relay and profile discovery.",
        USER_KINDS,
        link("https://nostr.directory/"),
        Auth::none()
    ),
    src!(
        156,
        "s156",
        "156 Threads Profiles",
        "Atlas G: Communities",
        "Threads public profile page.",
        USER_KINDS,
        link("https://www.threads.net/@{username}"),
        Auth::none()
    ),
    src!(
        157,
        "s157",
        "157 Snapchat Public Profiles",
        "Atlas G: Communities",
        "Snapchat public profile, map and story search.",
        USER_KINDS,
        link("https://www.snapchat.com/add/{username}"),
        Auth::none()
    ),
    src!(
        158,
        "s158",
        "158 VK Profiles and Groups",
        "Atlas G: Communities",
        "VK public profile and community search.",
        &["username", "name", "organization"],
        link("https://vk.com/search?c%5Bq%5D={q}"),
        Auth::none()
    ),
    src!(
        159,
        "s159",
        "159 OK.ru Profiles",
        "Atlas G: Communities",
        "Odnoklassniki public profile search.",
        &["username", "name"],
        link("https://ok.ru/search?st.query={q}"),
        Auth::none()
    ),
    src!(
        160,
        "s160",
        "160 Weibo, Zhihu and Bilibili",
        "Atlas G: Communities",
        "Chinese social and video platform search.",
        &["username", "name", "keyword"],
        link("https://s.weibo.com/weibo?q={q}"),
        Auth::none()
    ),
    src!(
        161,
        "s161",
        "161 LINE Official Accounts",
        "Atlas G: Communities",
        "LINE official account and public ID search.",
        &["username", "organization"],
        link("https://line.me/R/ti/p/@{username}"),
        Auth::none()
    ),
    src!(
        162,
        "s162",
        "162 Roblox Players and Groups",
        "Atlas G: Communities",
        "Roblox public profile and group lookup.",
        USER_KINDS,
        link("https://www.roblox.com/search/users?keyword={q}"),
        Auth::none()
    ),
    src!(
        163,
        "s163",
        "163 Minecraft UUID and Skins",
        "Atlas G: Communities",
        "Mojang profile lookup for a Minecraft username.",
        USER_KINDS,
        get(
            "https://api.mojang.com/users/profiles/minecraft/{username}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        164,
        "s164",
        "164 Xbox and PlayStation Gamertags",
        "Atlas G: Communities",
        "Console gamertag and public profile search.",
        USER_KINDS,
        link("https://xboxgamertag.com/search/{username}"),
        Auth::none()
    ),
    src!(
        165,
        "s165",
        "165 Chess.com and Lichess",
        "Atlas G: Communities",
        "Chess.com player profile and rating history.",
        USER_KINDS,
        get(
            "https://api.chess.com/pub/player/{username}",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        166,
        "s166",
        "166 Strava Athletes and Segments",
        "Atlas G: Communities",
        "Strava public athlete and segment activity.",
        &["username", "name"],
        link("https://www.strava.com/athletes/search?keywords={q}"),
        Auth::none()
    ),
    src!(
        167,
        "s167",
        "167 Spotify Artists and Users",
        "Atlas G: Communities",
        "Spotify public artist, playlist and user search.",
        &["name", "username", "keyword"],
        link("https://open.spotify.com/search/{q}"),
        Auth::none()
    ),
    src!(
        168,
        "s168",
        "168 Bandcamp Artists and Labels",
        "Atlas G: Communities",
        "Bandcamp artist, label and release search.",
        &["name", "username", "keyword"],
        link("https://bandcamp.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        169,
        "s169",
        "169 Goodreads Authors and Shelves",
        "Atlas G: Communities",
        "Goodreads book, author and public shelf search.",
        &["name", "keyword"],
        link("https://www.goodreads.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        170,
        "s170",
        "170 Letterboxd Films and Members",
        "Atlas G: Communities",
        "Letterboxd film, list and member search.",
        &["name", "username", "keyword"],
        link("https://letterboxd.com/search/{q}/"),
        Auth::none()
    ),
    src!(
        171,
        "s171",
        "171 MyAnimeList and AniList",
        "Atlas G: Communities",
        "Anime and manga profile and list search.",
        USER_KINDS,
        link("https://myanimelist.net/search/all?q={q}"),
        Auth::none()
    ),
    src!(
        172,
        "s172",
        "172 Product Hunt Launches",
        "Atlas G: Communities",
        "Product Hunt maker, launch and comment search.",
        &["name", "organization", "keyword"],
        link("https://www.producthunt.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        173,
        "s173",
        "173 IndieHackers Founders",
        "Atlas G: Communities",
        "IndieHackers founder and startup search.",
        &["name", "organization", "keyword"],
        link("https://www.indiehackers.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        174,
        "s174",
        "174 AngelList and Wellfound",
        "Atlas G: Communities",
        "Startup, founder and investor profiles.",
        &["name", "organization"],
        link("https://wellfound.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        175,
        "s175",
        "175 Crunchbase Organizations",
        "Atlas G: Communities",
        "Crunchbase company, funding and people search.",
        ORG_KINDS,
        link("https://www.crunchbase.com/textsearch?q={q}"),
        Auth::none()
    ),
    src!(
        176,
        "s176",
        "176 Patreon Creators",
        "Atlas G: Communities",
        "Patreon creator and tier search.",
        &["name", "username", "keyword"],
        link("https://www.patreon.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        177,
        "s177",
        "177 BuyMeACoffee and Ko-fi",
        "Atlas G: Communities",
        "Creator support page lookup.",
        &["name", "username"],
        link("https://ko-fi.com/{username}"),
        Auth::none()
    ),
    src!(
        178,
        "s178",
        "178 Linktree Bio Links",
        "Atlas G: Communities",
        "Linktree and bio-link aggregator profile.",
        USER_KINDS,
        link("https://linktr.ee/{username}"),
        Auth::none()
    ),
    src!(
        179,
        "s179",
        "179 About.me and Carrd",
        "Atlas G: Communities",
        "Personal bio page lookup.",
        USER_KINDS,
        link("https://about.me/{username}"),
        Auth::none()
    ),
    src!(
        180,
        "s180",
        "180 SlideShare and SpeakerDeck",
        "Atlas G: Communities",
        "Presentation and author search.",
        &["name", "organization", "keyword"],
        link("https://www.slideshare.net/search?searchfrom=header&q={q}"),
        Auth::none()
    ),
    src!(
        181,
        "s181",
        "181 Scribd and Issuu Documents",
        "Atlas G: Communities",
        "Document and uploader search.",
        &["name", "organization", "keyword"],
        link("https://www.scribd.com/search?query={q}"),
        Auth::none()
    ),
    src!(
        182,
        "s182",
        "182 Pastebin Alternatives",
        "Atlas G: Communities",
        "Rentry, Gist and public paste search.",
        &["keyword", "email", "username"],
        link("https://rentry.co/search?q={q}"),
        Auth::none()
    ),
    src!(
        183,
        "s183",
        "183 Forums and Bulletin Boards",
        "Atlas G: Communities",
        "Discourse, phpBB and vBulletin public forum search.",
        &["keyword", "username", "name"],
        link("https://discourse.org/search?q={q}"),
        Auth::none()
    ),
    src!(
        184,
        "s184",
        "184 IRC Networks and Channels",
        "Atlas G: Communities",
        "Public IRC network and channel directory.",
        &["username", "keyword"],
        link("https://netsplit.de/channels/"),
        Auth::none()
    ),
    src!(
        185,
        "s185",
        "185 Podcast Feeds and Transcripts",
        "Atlas G: Communities",
        "Podcast feeds, episode transcripts and show notes.",
        &["name", "keyword", "organization"],
        link("https://podcastindex.org/search?q={q}"),
        Auth::none()
    ),
    src!(
        186,
        "s186",
        "186 Wikipedia User Contributions",
        "Atlas G: Communities",
        "Wikipedia user contribution history, talk pages and edits.",
        USER_KINDS,
        get(
            "https://en.wikipedia.org/w/api.php?action=query&list=usercontribs&ucuser={username}&uclimit=20&format=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        187,
        "s187",
        "187 Wikidata Entities",
        "Atlas G: Communities",
        "Wikidata entity and identifier search.",
        DATA_KINDS,
        get(
            "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={q}&language=en&limit=10&format=json",
            Format::Json
        ),
        Auth::none()
    ),
    src!(
        188,
        "s188",
        "188 Fandom and MediaWiki Wikis",
        "Atlas G: Communities",
        "Fandom community wiki search.",
        DATA_KINDS,
        get(
            "https://community.fandom.com/wiki/Special:Search?query={q}",
            Format::Html
        ),
        Auth::none()
    ),
    src!(
        189,
        "s189",
        "189 Kaggle Datasets",
        "Atlas G: Communities",
        "Kaggle dataset, notebook and competitor search.",
        &["name", "username", "keyword"],
        link("https://www.kaggle.com/search?q={q}"),
        Auth::none()
    ),
    src!(
        190,
        "s190",
        "190 HuggingFace Models",
        "Atlas G: Communities",
        "HuggingFace model and dataset search.",
        &["name", "username", "organization", "keyword"],
        get("https://huggingface.co/api/models?search={q}&limit=20", Format::Json),
        Auth::none()
    ),
];
