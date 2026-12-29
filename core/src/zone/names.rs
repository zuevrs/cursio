//! The time zones of the world by name, for a computer that has no zone files to read. A Windows keeps none, where every other system has them in
//! `/usr/share/zoneinfo` (`Zone::named`); without this table a schedule that says `Europe/Moscow` or `America/New_York` could only be run on a computer that is in
//! that very zone, and every other name was turned away.
//!
//! For each place of the database of time zones (IANA, version 2026e) the table has the rule that its clocks follow from today on, written as the POSIX rule that
//! `Zone::posix` reads: `<+01>-1<+02>,M3.5.0,M10.5.0/3` is one hour east of Greenwich and two in summer, from the last Sunday of March at 02:00 (standard time) to the last
//! Sunday of October at 03:00 (summer time). A rule has no history, so it is the rule of today for every date, as the own zone of a Windows computer is
//! (`Zone::of_windows`): it is right for a time that is yet to come, which is what a schedule is for, and not for the offset of a date before the place last changed
//! its clocks. 9 names changed theirs in 2026 and have the clock they keep now: Africa/Casablanca, Africa/El_Aaiun, America/Edmonton, America/Inuvik, America/Vancouver, America/Winnipeg, Canada/Central, Canada/Mountain, Canada/Pacific.
//!
//! The rules were not typed in. Each was found from the offsets that the database gives to the place on every day of 2027 to 2035, and was kept only where it gives the
//! offset of the database at every sixth hour from the day it was made (12 November 2026) to the end of 2035; a place whose clocks follow no rule that these years repeat
//! would have been left out, and none was. Where a computer has zone files of its own, the tests read a sample of them against this table (`names_tests`).

/// The rules, and the places that keep each: a rule is shared by every place whose clocks it is, and their names are written with one space between them.
const RULES: &[(&str, &str)] = &[
    ("<-01>1", "Atlantic/Cape_Verde Etc/GMT+1"),
    ("<-01>1<+00>,M3.5.0/0,M10.5.0/1", "Atlantic/Azores"),
    ("<-02>2", "America/Noronha Atlantic/South_Georgia Brazil/DeNoronha Etc/GMT+2"),
    ("<-02>2<-01>,M3.4.4/71,M10.5.0/0", "America/Godthab America/Nuuk America/Scoresbysund"),
    (
        "<-03>3",
        "America/Araguaina America/Argentina/Buenos_Aires America/Argentina/Catamarca America/Argentina/ComodRivadavia America/Argentina/Cordoba \
         America/Argentina/Jujuy America/Argentina/La_Rioja America/Argentina/Mendoza America/Argentina/Rio_Gallegos America/Argentina/Salta \
         America/Argentina/San_Juan America/Argentina/San_Luis America/Argentina/Tucuman America/Argentina/Ushuaia America/Asuncion America/Bahia \
         America/Belem America/Buenos_Aires America/Catamarca America/Cayenne America/Cordoba America/Coyhaique America/Fortaleza America/Jujuy \
         America/Maceio America/Mendoza America/Montevideo America/Paramaribo America/Punta_Arenas America/Recife America/Rosario America/Santarem \
         America/Sao_Paulo Antarctica/Palmer Antarctica/Rothera Atlantic/Stanley Brazil/East Etc/GMT+3",
    ),
    ("<-03>3<-02>,M3.2.0,M11.1.0", "America/Miquelon"),
    ("<-0330>3:30<-0230>,M3.2.0,M11.1.0", "America/St_Johns Canada/Newfoundland"),
    (
        "<-04>4",
        "America/Anguilla America/Antigua America/Aruba America/Barbados America/Blanc-Sablon America/Boa_Vista America/Campo_Grande \
         America/Caracas America/Cuiaba America/Curacao America/Dominica America/Grenada America/Guadeloupe America/Guyana America/Kralendijk \
         America/La_Paz America/Lower_Princes America/Manaus America/Marigot America/Martinique America/Montserrat America/Port_of_Spain \
         America/Porto_Velho America/Puerto_Rico America/Santo_Domingo America/St_Barthelemy America/St_Kitts America/St_Lucia America/St_Thomas \
         America/St_Vincent America/Tortola America/Virgin Brazil/West Etc/GMT+4",
    ),
    (
        "<-04>4<-03>,M3.2.0,M11.1.0",
        "America/Glace_Bay America/Goose_Bay America/Halifax America/Moncton America/Thule Atlantic/Bermuda Canada/Atlantic",
    ),
    ("<-04>4<-03>,M9.1.6/24,M4.1.6/24", "America/Santiago Chile/Continental"),
    (
        "<-05>5",
        "America/Bogota America/Cancun America/Cayman America/Coral_Harbour America/Eirunepe America/Guayaquil America/Jamaica America/Lima \
         America/Panama America/Porto_Acre America/Rio_Branco America/Winnipeg Brazil/Acre Canada/Central EST Etc/GMT+5 Jamaica",
    ),
    (
        "<-05>5<-04>,M3.2.0,M11.1.0",
        "America/Detroit America/Fort_Wayne America/Grand_Turk America/Indiana/Marengo America/Indiana/Petersburg America/Indiana/Vevay \
         America/Indiana/Vincennes America/Indiana/Winamac America/Indianapolis America/Iqaluit America/Kentucky/Monticello America/Louisville \
         America/Montreal America/Nassau America/New_York America/Port-au-Prince America/Toronto Canada/Eastern EST5EDT US/East-Indiana US/Eastern \
         US/Michigan",
    ),
    ("<-05>5<-04>,M3.2.0/0,M11.1.0/1", "America/Havana Cuba"),
    (
        "<-06>6",
        "America/Bahia_Banderas America/Belize America/Chihuahua America/Costa_Rica America/Edmonton America/El_Salvador America/Guatemala \
         America/Inuvik America/Managua America/Merida America/Mexico_City America/Monterrey America/Regina America/Swift_Current \
         America/Tegucigalpa Canada/Mountain Canada/Saskatchewan Etc/GMT+6 Mexico/General Pacific/Galapagos",
    ),
    (
        "<-06>6<-05>,M3.2.0,M11.1.0",
        "America/Chicago America/Indiana/Knox America/Indiana/Tell_City America/Knox_IN America/Matamoros America/Menominee \
         America/North_Dakota/Beulah America/North_Dakota/Center America/North_Dakota/New_Salem America/Ojinaga America/Rankin_Inlet \
         America/Resolute CST6CDT US/Central US/Indiana-Starke",
    ),
    ("<-06>6<-05>,M9.1.6/22,M4.1.6/22", "Chile/EasterIsland Pacific/Easter"),
    (
        "<-07>7",
        "America/Creston America/Dawson America/Dawson_Creek America/Fort_Nelson America/Hermosillo America/Mazatlan America/Phoenix \
         America/Vancouver America/Whitehorse Canada/Pacific Canada/Yukon Etc/GMT+7 MST Mexico/BajaSur US/Arizona",
    ),
    (
        "<-07>7<-06>,M3.2.0,M11.1.0",
        "America/Boise America/Cambridge_Bay America/Ciudad_Juarez America/Denver America/Shiprock MST7MDT Navajo US/Mountain",
    ),
    ("<-08>8", "Etc/GMT+8 Pacific/Pitcairn"),
    (
        "<-08>8<-07>,M3.2.0,M11.1.0",
        "America/Ensenada America/Los_Angeles America/Santa_Isabel America/Tijuana Mexico/BajaNorte PST8PDT US/Pacific",
    ),
    ("<-09>9", "Etc/GMT+9 Pacific/Gambier"),
    (
        "<-09>9<-08>,M3.2.0,M11.1.0",
        "America/Anchorage America/Juneau America/Metlakatla America/Nome America/Sitka America/Yakutat US/Alaska",
    ),
    ("<-0930>9:30", "Pacific/Marquesas"),
    (
        "<-10>10",
        "Etc/GMT+10 HST Pacific/Honolulu Pacific/Johnston Pacific/Rarotonga Pacific/Tahiti US/Hawaii",
    ),
    ("<-10>10<-09>,M3.2.0,M11.1.0", "America/Adak America/Atka US/Aleutian"),
    ("<-11>11", "Etc/GMT+11 Pacific/Midway Pacific/Niue Pacific/Pago_Pago Pacific/Samoa US/Samoa"),
    ("<-12>12", "Etc/GMT+12"),
    (
        "<+00>0",
        "Africa/Abidjan Africa/Accra Africa/Bamako Africa/Banjul Africa/Bissau Africa/Casablanca Africa/Conakry Africa/Dakar Africa/El_Aaiun \
         Africa/Freetown Africa/Lome Africa/Monrovia Africa/Nouakchott Africa/Ouagadougou Africa/Sao_Tome Africa/Timbuktu America/Danmarkshavn \
         Atlantic/Reykjavik Atlantic/St_Helena Etc/GMT Etc/GMT+0 Etc/GMT-0 Etc/GMT0 Etc/Greenwich Etc/UCT Etc/UTC Etc/Universal Etc/Zulu GMT GMT+0 \
         GMT-0 GMT0 Greenwich Iceland UCT Universal Zulu",
    ),
    (
        "<+00>0<+01>,M3.5.0/1,M10.5.0",
        "Atlantic/Canary Atlantic/Faeroe Atlantic/Faroe Atlantic/Madeira Eire Europe/Belfast Europe/Dublin Europe/Guernsey Europe/Isle_of_Man \
         Europe/Jersey Europe/Lisbon Europe/London GB GB-Eire Portugal WET",
    ),
    ("<+00>0<+02>-2,M3.5.0/1,M10.5.0/3", "Antarctica/Troll"),
    (
        "<+01>-1",
        "Africa/Algiers Africa/Bangui Africa/Brazzaville Africa/Douala Africa/Kinshasa Africa/Lagos Africa/Libreville Africa/Luanda Africa/Malabo \
         Africa/Ndjamena Africa/Niamey Africa/Porto-Novo Africa/Tunis Etc/GMT-1",
    ),
    (
        "<+01>-1<+02>,M3.5.0,M10.5.0/3",
        "Africa/Ceuta Arctic/Longyearbyen Atlantic/Jan_Mayen CET Europe/Amsterdam Europe/Andorra Europe/Belgrade Europe/Berlin Europe/Bratislava \
         Europe/Brussels Europe/Budapest Europe/Busingen Europe/Copenhagen Europe/Gibraltar Europe/Ljubljana Europe/Luxembourg Europe/Madrid \
         Europe/Malta Europe/Monaco Europe/Oslo Europe/Paris Europe/Podgorica Europe/Prague Europe/Rome Europe/San_Marino Europe/Sarajevo \
         Europe/Skopje Europe/Stockholm Europe/Tirane Europe/Vaduz Europe/Vatican Europe/Vienna Europe/Warsaw Europe/Zagreb Europe/Zurich MET \
         Poland",
    ),
    (
        "<+02>-2",
        "Africa/Blantyre Africa/Bujumbura Africa/Gaborone Africa/Harare Africa/Johannesburg Africa/Juba Africa/Khartoum Africa/Kigali \
         Africa/Lubumbashi Africa/Lusaka Africa/Maputo Africa/Maseru Africa/Mbabane Africa/Tripoli Africa/Windhoek Etc/GMT-2 Europe/Kaliningrad \
         Libya",
    ),
    ("<+02>-2<+03>,M3.4.4/26,M10.5.0", "Asia/Jerusalem Asia/Tel_Aviv Israel"),
    ("<+02>-2<+03>,M3.4.4/50,M10.5.6", "Asia/Gaza Asia/Hebron"),
    ("<+02>-2<+03>,M3.5.0/0,M10.5.0/0", "Asia/Beirut"),
    (
        "<+02>-2<+03>,M3.5.0/3,M10.5.0/4",
        "Asia/Famagusta Asia/Nicosia EET Europe/Athens Europe/Bucharest Europe/Chisinau Europe/Helsinki Europe/Kiev Europe/Kyiv Europe/Mariehamn \
         Europe/Nicosia Europe/Riga Europe/Sofia Europe/Tallinn Europe/Tiraspol Europe/Vilnius",
    ),
    ("<+02>-2<+03>,M4.5.5/0,M10.5.4/24", "Africa/Cairo Egypt"),
    (
        "<+03>-3",
        "Africa/Addis_Ababa Africa/Asmara Africa/Asmera Africa/Dar_es_Salaam Africa/Djibouti Africa/Kampala Africa/Mogadishu Africa/Nairobi \
         Antarctica/Syowa Asia/Aden Asia/Amman Asia/Baghdad Asia/Bahrain Asia/Damascus Asia/Istanbul Asia/Kuwait Asia/Qatar Asia/Riyadh Etc/GMT-3 \
         Europe/Istanbul Europe/Kirov Europe/Minsk Europe/Moscow Europe/Simferopol Europe/Volgograd Indian/Antananarivo Indian/Comoro \
         Indian/Mayotte Turkey W-SU",
    ),
    ("<+0330>-3:30", "Asia/Tehran Iran"),
    (
        "<+04>-4",
        "Asia/Baku Asia/Dubai Asia/Muscat Asia/Tbilisi Asia/Yerevan Etc/GMT-4 Europe/Astrakhan Europe/Samara Europe/Saratov Europe/Ulyanovsk \
         Indian/Mahe Indian/Mauritius Indian/Reunion",
    ),
    ("<+0430>-4:30", "Asia/Kabul"),
    (
        "<+05>-5",
        "Antarctica/Mawson Antarctica/Vostok Asia/Almaty Asia/Aqtau Asia/Aqtobe Asia/Ashgabat Asia/Ashkhabad Asia/Atyrau Asia/Dushanbe Asia/Karachi \
         Asia/Oral Asia/Qostanay Asia/Qyzylorda Asia/Samarkand Asia/Tashkent Asia/Yekaterinburg Etc/GMT-5 Indian/Kerguelen Indian/Maldives",
    ),
    ("<+0530>-5:30", "Asia/Calcutta Asia/Colombo Asia/Kolkata"),
    ("<+0545>-5:45", "Asia/Kathmandu Asia/Katmandu"),
    (
        "<+06>-6",
        "Asia/Bishkek Asia/Dacca Asia/Dhaka Asia/Kashgar Asia/Omsk Asia/Thimbu Asia/Thimphu Asia/Urumqi Etc/GMT-6 Indian/Chagos",
    ),
    ("<+0630>-6:30", "Asia/Rangoon Asia/Yangon Indian/Cocos"),
    (
        "<+07>-7",
        "Antarctica/Davis Asia/Bangkok Asia/Barnaul Asia/Ho_Chi_Minh Asia/Hovd Asia/Jakarta Asia/Krasnoyarsk Asia/Novokuznetsk Asia/Novosibirsk \
         Asia/Phnom_Penh Asia/Pontianak Asia/Saigon Asia/Tomsk Asia/Vientiane Etc/GMT-7 Indian/Christmas",
    ),
    (
        "<+08>-8",
        "Antarctica/Casey Asia/Brunei Asia/Chongqing Asia/Chungking Asia/Harbin Asia/Hong_Kong Asia/Irkutsk Asia/Kuala_Lumpur Asia/Kuching \
         Asia/Macao Asia/Macau Asia/Makassar Asia/Manila Asia/Shanghai Asia/Singapore Asia/Taipei Asia/Ujung_Pandang Asia/Ulaanbaatar \
         Asia/Ulan_Bator Australia/Perth Australia/West Etc/GMT-8 Hongkong PRC ROC Singapore",
    ),
    ("<+0845>-8:45", "Australia/Eucla"),
    (
        "<+09>-9",
        "Asia/Chita Asia/Dili Asia/Jayapura Asia/Khandyga Asia/Pyongyang Asia/Seoul Asia/Tokyo Asia/Yakutsk Etc/GMT-9 Japan Pacific/Palau ROK",
    ),
    ("<+0930>-9:30", "Australia/Darwin Australia/North"),
    ("<+0930>-9:30<+1030>,M10.1.0,M4.1.0/3", "Australia/Adelaide Australia/Broken_Hill Australia/South Australia/Yancowinna"),
    (
        "<+10>-10",
        "Antarctica/DumontDUrville Asia/Ust-Nera Asia/Vladivostok Australia/Brisbane Australia/Lindeman Australia/Queensland Etc/GMT-10 \
         Pacific/Chuuk Pacific/Guam Pacific/Port_Moresby Pacific/Saipan Pacific/Truk Pacific/Yap",
    ),
    (
        "<+10>-10<+11>,M10.1.0,M4.1.0/3",
        "Antarctica/Macquarie Australia/ACT Australia/Canberra Australia/Currie Australia/Hobart Australia/Melbourne Australia/NSW Australia/Sydney \
         Australia/Tasmania Australia/Victoria",
    ),
    ("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0", "Australia/LHI Australia/Lord_Howe"),
    (
        "<+11>-11",
        "Asia/Magadan Asia/Sakhalin Asia/Srednekolymsk Etc/GMT-11 Pacific/Bougainville Pacific/Efate Pacific/Guadalcanal Pacific/Kosrae \
         Pacific/Noumea Pacific/Pohnpei Pacific/Ponape",
    ),
    ("<+11>-11<+12>,M10.1.0,M4.1.0/3", "Pacific/Norfolk"),
    (
        "<+12>-12",
        "Asia/Anadyr Asia/Kamchatka Etc/GMT-12 Kwajalein Pacific/Fiji Pacific/Funafuti Pacific/Kwajalein Pacific/Majuro Pacific/Nauru \
         Pacific/Tarawa Pacific/Wake Pacific/Wallis",
    ),
    ("<+12>-12<+13>,M9.5.0,M4.1.0/3", "Antarctica/McMurdo Antarctica/South_Pole NZ Pacific/Auckland"),
    ("<+1245>-12:45<+1345>,M9.5.0/2:45,M4.1.0/3:45", "NZ-CHAT Pacific/Chatham"),
    (
        "<+13>-13",
        "Etc/GMT-13 Pacific/Apia Pacific/Enderbury Pacific/Fakaofo Pacific/Kanton Pacific/Tongatapu",
    ),
    ("<+14>-14", "Etc/GMT-14 Pacific/Kiritimati"),
];

/// The rule of the place called `name`, in any case (a name is spelt with capitals in the database, and people write it as they please).
pub(super) fn rule_of(name: &str) -> Option<&'static str> {
    RULES.iter().find(|(_, places)| places.split(' ').any(|place| place.eq_ignore_ascii_case(name))).map(|(rule, _)| *rule)
}

/// Every place of the table, with its rule.
#[cfg(any(test, test_support))]
pub(super) fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    RULES.iter().flat_map(|(rule, places)| places.split(' ').map(move |place| (place, *rule)))
}
