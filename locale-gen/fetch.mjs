// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Downloads Unicode CLDR data at a pinned release and condenses it into
// `cldr/cldr-condensed.json`, the input to the Rust generator in `src/main.rs`.
//
// Run:  node fetch.mjs (about 1,000 small downloads, a minute or so)
//
// The condensed file is checked in so the generator is reproducible offline.
// Re-run this only when bumping CLDR_TAG.

const CLDR_TAG = '48.2.1';
const BASE = `https://raw.githubusercontent.com/unicode-org/cldr-json/${CLDR_TAG}/cldr-json`;

// CLDR locale ids to condense. Chosen to cover every language and region subtag
// that `ValueFormat` already recognises, plus the desktop app's UI languages.
const LOCALES = [
  // Bare language entries (fallback when no region subtag is supplied)
  'en', 'de', 'fr', 'es', 'pt', 'it', 'nl', 'ro', 'hr', 'sl', 'el', 'tr',
  'pl', 'cs', 'sv', 'fi', 'hu', 'sk', 'et', 'lv', 'lt', 'da', 'nb', 'nn',
  'ru', 'uk', 'bg', 'id', 'ja', 'ko', 'th', 'ms', 'hi', 'bn', 'ta', 'te',
  'mr', 'gu', 'kn', 'ml', 'ar', 'he', 'vi', 'is', 'zh', 'zh-Hant',
  // Region-qualified entries
  'de-DE', 'de-AT', 'de-CH', 'de-LU',
  'en-US', 'en-GB', 'en-CA', 'en-IE', 'en-MT', 'en-AU', 'en-NZ', 'en-ZA',
  'en-SG', 'en-HK', 'en-PH', 'en-IN',
  'fr-FR', 'fr-BE', 'fr-CH', 'fr-CA', 'fr-LU',
  'es-ES', 'es-MX', 'es-CO', 'es-CL', 'es-AR', 'es-US',
  'pt-PT', 'pt-BR',
  'it-IT', 'it-CH',
  'nl-NL', 'nl-BE',
  'el-GR', 'el-CY',
  'ar-SA', 'ar-AE', 'ar-EG',
  'zh-Hans-CN', 'zh-Hant-TW', 'zh-Hant-HK',
  'ro-RO', 'hr-HR', 'sl-SI', 'tr-TR', 'pl-PL', 'cs-CZ', 'sv-SE', 'fi-FI',
  'hu-HU', 'sk-SK', 'et-EE', 'lv-LV', 'lt-LT', 'da-DK', 'nb-NO', 'ru-RU',
  'uk-UA', 'bg-BG', 'id-ID', 'ja-JP', 'ko-KR', 'th-TH', 'ms-MY', 'hi-IN',
  'he-IL', 'vi-VN', 'is-IS',
];

// Further languages: those a country uses officially, where CLDR has the names
// and patterns. Serbian is in Latin script, as Windows' default for Serbia;
// the lookup drops a tag's script, so one has to be chosen (`SCRIPTS`).
const MORE_LANGUAGES = [
  'af', 'am', 'az', 'be', 'bs', 'ca', 'cy', 'eu', 'fa', 'fil', 'fo', 'ga', 'gl',
  'ha', 'hy', 'ig', 'ka', 'kk', 'km', 'ky', 'lb', 'lo', 'mk', 'mn', 'mt', 'my',
  'ne', 'or', 'pa', 'ps', 'si', 'so', 'sq', 'sr-Latn', 'sw', 'tg', 'ti', 'tk',
  'ur', 'uz', 'yo', 'zu',
];
const SCRIPTS = { sr: 'Latn' };

// The language whose separators and currency stand for a country, where CLDR's
// likely one isn't what its offices use, or has no data for the country.
const MAIN_LANGUAGE = {
  BI: 'fr', BT: 'en', CF: 'fr', CW: 'nl', BQ: 'nl', ER: 'en', GH: 'en', GL: 'da', HT: 'fr',
  LS: 'en', MG: 'fr', ML: 'fr', MU: 'en', MV: 'en', NA: 'en', NE: 'fr', PG: 'en', PW: 'en',
  PY: 'es', RW: 'en', SC: 'en', SN: 'fr', TO: 'en', TV: 'en', VU: 'en', WS: 'en', ZW: 'en',
  AS: 'en', TK: 'en', AF: 'fa', CC: 'en',
};

// Countries where a foreign currency is legal tender beside their own.
const OWN_CURRENCY = { BT: 'BTN', HT: 'HTG', LS: 'LSL', NA: 'NAD', PA: 'PAB' };

// Dzongkha has no Latin-digit names worth shipping, so Bhutan is written here.
const REGION_FORMATS = { BT: ['.', ',', 'Nu.'] };

// Region -> the region's currency comes from supplemental/currencyData.json.
// A locale with no region subtag inherits the currency of CLDR's default
// region for that language, resolved below from `likelySubtags`.

async function getJson(url, tries = 4) {
  try {
    const res = await fetch(url);
    if (res.status === 404) return null;
    if (!res.ok) throw new Error(`${res.status} ${url}`);
    return await res.json();
  } catch (e) {
    // A locale silently missing would change the table, so never give up quietly.
    if (tries <= 1) throw e;
    await new Promise((done) => setTimeout(done, 1000));
    return getJson(url, tries - 1);
  }
}

function pick(obj, keys) {
  const out = {};
  for (const k of keys) if (obj && obj[k] !== undefined) out[k] = obj[k];
  return out;
}

const currencyData = await getJson(`${BASE}/cldr-core/supplemental/currencyData.json`);
const likely = await getJson(`${BASE}/cldr-core/supplemental/likelySubtags.json`);
const available = await getJson(`${BASE}/cldr-core/availableLocales.json`);
const territories = await getJson(`${BASE}/cldr-core/supplemental/territoryInfo.json`);
if (!currencyData || !likely || !available || !territories) throw new Error('supplemental fetch failed');

const regionCurrency = {};
for (const [region, entries] of Object.entries(currencyData.supplemental.currencyData.region)) {
  // Entries are ordered oldest-first; the current one has _from but no _to.
  for (const entry of entries) {
    const [code, meta] = Object.entries(entry)[0];
    if (!meta._to && meta._tender !== 'false') regionCurrency[region] = code;
  }
}

Object.assign(regionCurrency, OWN_CURRENCY);

const likelySubtags = likely.supplemental.likelySubtags;

function regionFor(loc) {
  const parts = loc.split('-');
  const last = parts[parts.length - 1];
  if (last.length === 2 && last === last.toUpperCase()) return last;
  const expanded = likelySubtags[loc] || likelySubtags[parts[0]];
  if (!expanded) return null;
  const ep = expanded.split('-');
  return ep[ep.length - 1];
}

const out = { cldrVersion: CLDR_TAG, locales: {} };

// `node fetch.mjs --reuse` recomputes only the alias maps from the checked-in
// condensed file, skipping the downloads. Use it when editing alias rules.
const REUSE = process.argv.includes('--reuse');
if (REUSE) {
  const prev = JSON.parse((await import('node:fs')).readFileSync('cldr/cldr-condensed.json', 'utf8'));
  out.locales = prev.locales;
  out.regionFormats = prev.regionFormats;
  out.variantAliases = prev.variantAliases;
}

async function condense(loc) {
  const numbers = await getJson(`${BASE}/cldr-numbers-full/main/${loc}/numbers.json`);
  const dates = await getJson(`${BASE}/cldr-dates-full/main/${loc}/ca-gregorian.json`);
  if (!numbers || !dates) return null;

  const n = numbers.main[loc].numbers;
  const ns = n.defaultNumberingSystem === 'latn' ? 'latn' : n.defaultNumberingSystem;
  const sym = n[`symbols-numberSystem-latn`];
  const curFmt = n[`currencyFormats-numberSystem-latn`];
  const decFmt = n[`decimalFormats-numberSystem-latn`];

  const g = dates.main[loc].dates.calendars.gregorian;

  const region = regionFor(loc);
  const currencyCode = (region && regionCurrency[region]) || 'USD';

  const currencies = await getJson(`${BASE}/cldr-numbers-full/main/${loc}/currencies.json`);
  const cEntry = currencies && currencies.main[loc].numbers.currencies[currencyCode];
  const currencySymbol = (cEntry && (cEntry['symbol-alt-narrow'] || cEntry.symbol)) || currencyCode;

  return {
    region,
    defaultNumberingSystem: ns,
    symbols: pick(sym, [
      'decimal', 'group', 'list', 'percentSign', 'plusSign', 'minusSign',
      'approximatelySign', 'exponential', 'superscriptingExponent',
      'perMille', 'infinity', 'nan', 'timeSeparator',
    ]),
    decimalStandard: decFmt.standard,
    currency: {
      code: currencyCode,
      symbol: currencySymbol,
      standard: curFmt.standard,
      accounting: curFmt.accounting,
    },
    dates: {
      monthsWide: Object.values(g.months.format.wide),
      monthsAbbrev: Object.values(g.months.format.abbreviated),
      monthsNarrow: Object.values(g.months['stand-alone'].narrow),
      daysWide: g.days.format.wide,
      daysAbbrev: g.days.format.abbreviated,
      am: g.dayPeriods.format.abbreviated.am,
      pm: g.dayPeriods.format.abbreviated.pm,
      dateFormats: pick(g.dateFormats, ['full', 'long', 'medium', 'short']),
      timeFormats: pick(g.timeFormats, ['full', 'long', 'medium', 'short']),
      dateTimeFormats: pick(g.dateTimeFormats, ['full', 'long', 'medium', 'short']),
    },
  };
}

/** `condense` of every id, a few at a time. Ids CLDR doesn't ship are left out. */
async function condenseAll(ids) {
  const found = {};
  const queue = [...ids];
  const worker = async () => {
    while (queue.length) {
      const id = queue.shift();
      const data = await condense(id);
      if (data) found[id] = data;
    }
  };
  await Promise.all(Array.from({ length: 12 }, worker));
  return Object.fromEntries(ids.filter((id) => found[id]).map((id) => [id, found[id]]));
}

/** Any space as a plain one, without direction marks: how `ValueFormat` writes separators. */
const plain = (s) => s.replace(/[\u00a0\u2009\u202f]/g, ' ').replace(/[\u200e\u200f\u061c]/g, '').replace(/\u2019/g, "'");

if (!REUSE) {
  out.locales = await condenseAll(LOCALES);
  const listed = new Set(Object.keys(out.locales));
  Object.assign(out.locales, await condenseAll(MORE_LANGUAGES));

  // Regional variants of every language above. One that only differs in its
  // currency (which ValueFormat decides) is an alias of the one it equals.
  //
  // Not a listed language in a listed country (`en-DE`): those tags already
  // resolve to the bare language, and an entry would change existing projects.
  const listedLanguages = new Set([...listed].map((l) => l.split('-')[0]));
  const listedRegions = new Set([...listed].map((l) => out.locales[l].region));
  const languages = new Set(Object.keys(out.locales).map((l) => l.split('-')[0]));
  const variants = available.availableLocales.full.filter((id) => {
    const parts = id.split('-');
    const region = parts[parts.length - 1];
    if (!languages.has(parts[0]) || !/^[A-Z]{2}$/.test(region) || listed.has(id)) return false;
    if (listedLanguages.has(parts[0]) && listedRegions.has(region)) return false;
    return id === 'zh-Hant-MO' || parts.length === 2 || (parts.length === 3 && SCRIPTS[parts[0]] === parts[1]);
  });
  const fetchedVariants = await condenseAll(variants);

  const patterns = (l) => JSON.stringify([
    l.symbols, l.decimalStandard, l.currency.standard, l.currency.accounting, l.dates,
  ]);
  const seen = new Map();
  for (const [id, l] of Object.entries(out.locales)) {
    const key = id.split('-')[0] + patterns(l);
    if (!seen.has(key)) seen.set(key, id);
  }
  out.variantAliases = {};
  for (const [id, l] of Object.entries(fetchedVariants)) {
    const key = id.split('-')[0] + patterns(l);
    const parts = id.split('-');
    const tag = `${parts[0]}-${parts[parts.length - 1]}`;
    if (seen.has(key)) {
      out.variantAliases[tag] = seen.get(key);
    } else {
      seen.set(key, id);
      out.locales[id] = l;
      if (id !== tag) out.variantAliases[tag] = id;
    }
  }

  // Separators and currency of every country.
  const everything = { ...fetchedVariants, ...out.locales };
  const find = (lang, region) => {
    const script = SCRIPTS[lang] ? `${lang}-${SCRIPTS[lang]}` : lang;
    const likelyId = (likelySubtags[`${lang}-${region}`] || '').split('-').slice(0, 2).join('-');
    const ids = [`${script}-${region}`, `${lang}-${region}`, `${likelyId}-${region}`];
    const exact = ids.map((id) => everything[id]).find(Boolean);
    if (exact) return exact;
    return [script, lang].map((id) => everything[id]).find((l) => l && l.region === region);
  };
  out.regionFormats = { ...REGION_FORMATS };
  for (const [region, info] of Object.entries(territories.supplemental.territoryInfo)) {
    if (!/^[A-Z]{2}$/.test(region) || region === 'ZZ' || REGION_FORMATS[region]) continue;
    const official = Object.entries(info.languagePopulation ?? {})
      .sort(([, a], [, b]) => Boolean(b._officialStatus) - Boolean(a._officialStatus) || b._populationPercent - a._populationPercent)
      .map(([lang]) => lang.split('_')[0]);
    const likelyLanguage = (likelySubtags[`und-${region}`] || '').split('-')[0];
    const candidates = [MAIN_LANGUAGE[region], likelyLanguage, ...official, 'en'].filter(Boolean);
    const locale = candidates.map((lang) => find(lang, region)).find(Boolean);
    if (!locale) { console.error(`no separators for ${region}`); continue; }
    const row = (l) => [plain(l.symbols.decimal), plain(l.symbols.group), plain(l.currency.symbol).replace(/\u200b/g, '') || l.currency.code];
    const main = row(locale);
    out.regionFormats[region] = main;
    // Another language of the country that separates numbers differently.
    for (const lang of listedRegions.has(region) ? [] : languages) {
      const other = find(lang, region);
      if (other && JSON.stringify(row(other).slice(0, 2)) !== JSON.stringify(main.slice(0, 2))) {
        out.regionFormats[`${lang}-${region}`] = [...row(other).slice(0, 2), main[2]];
      }
    }
  }
}

// ---------------------------------------------------------------------------
// Alias maps.
//
// CLDR omits a locale id when it is the default for its language: there is no
// `de-DE` because `de` already is `de-DE`, no `pt-BR` because Portuguese
// defaults to Brazil. Resolve those collapses here so the Rust lookup can be a
// plain table probe with no subtag algebra at runtime.
// ---------------------------------------------------------------------------

const fetched = new Set(Object.keys(out.locales));

/** Collapse `lang-REGION` onto whichever locale id CLDR actually ships. */
function canonical(lang, region) {
  const exact = `${lang}-${region}`;
  if (fetched.has(exact)) return exact;
  if (out.variantAliases[exact]) return out.variantAliases[exact];

  // A language's default region collapses onto the bare id: CLDR ships no
  // `de-DE` because `de` already is `de-DE`, and no `pt-BR` because Portuguese
  // defaults to Brazil rather than Portugal.
  const langParts = (likelySubtags[lang] || '').split('-');
  const defaultRegion = langParts[langParts.length - 1];
  if (region === defaultRegion && fetched.has(lang)) return lang;

  // Otherwise resolve the script CLDR would infer for this region and probe
  // `lang-Script-REGION` then `lang-Script`. This is what separates zh-TW
  // (Traditional) from zh-CN (Simplified), which share a language subtag.
  const parts = (likelySubtags[exact] || likelySubtags[lang] || '').split('-');
  if (parts.length === 3) {
    const withScript = `${parts[0]}-${parts[1]}-${region}`;
    if (fetched.has(withScript)) return withScript;
    const scriptOnly = `${parts[0]}-${parts[1]}`;
    if (fetched.has(scriptOnly)) return scriptOnly;
  }

  return fetched.has(lang) ? lang : null;
}

const languages = new Set([...fetched].map((l) => l.split('-')[0]));
const regions = [...new Set([...Object.values(out.locales).map((l) => l.region), ...Object.keys(out.variantAliases).map((t) => t.split('-')[1])].filter(Boolean))].sort();

// language -> locale id  (no region subtag supplied)
out.languageAliases = {};
for (const lang of languages) {
  const id = fetched.has(lang) ? lang : `${lang}-${SCRIPTS[lang]}`;
  if (id) out.languageAliases[lang] = id;
}

// "lang-REGION" -> locale id
out.localeAliases = {};
for (const lang of languages) {
  for (const region of regions) {
    const id = canonical(lang, region);
    // An alias onto the bare language says the variant was checked and is the same.
    const tag = `${lang}-${region}`;
    if (id && (id !== lang || out.variantAliases[tag])) out.localeAliases[tag] = id;
  }
}

// region -> locale id. Codcel resolves the region subtag ahead of the language
// subtag for number and currency conventions, so `en-PT` formats like Portugal.
// Prefer a bare-language entry for the region over a qualified one.
out.regionAliases = {};
for (const region of regions) {
  const candidates = Object.entries(out.locales)
    .filter(([, v]) => v.region === region)
    .map(([k]) => k)
    .sort((a, b) => a.split('-').length - b.split('-').length || a.length - b.length);
  // A country of several languages: its main one, for those added after the first list.
  const listedFirst = candidates.filter((id) => LOCALES.includes(id));
  const main = (MAIN_LANGUAGE[region] || (likelySubtags[`und-${region}`] || '').split('-')[0]) || 'en';
  const mainId = canonical(main, region);
  if (listedFirst.length) out.regionAliases[region] = listedFirst[0];
  else if (mainId) out.regionAliases[region] = mainId;
  else if (candidates.length) out.regionAliases[region] = candidates[0];
}

// language -> its script here, and its main country, for a tag without one.
out.languages = {};
for (const lang of languages) {
  const [, script, region] = likelySubtags[lang]?.split('-') ?? (lang === 'en' ? ['en', 'Latn', 'US'] : []);
  if (!region) throw new Error(`no main country for ${lang}`);
  out.languages[lang] = [SCRIPTS[lang] ?? script, region];
}

const fs = await import('node:fs');
fs.writeFileSync('cldr/cldr-condensed.json', JSON.stringify(out, null, 1) + '\n');
console.error(
  `\nwrote cldr/cldr-condensed.json — ${Object.keys(out.locales).length} locales, ` +
    `${Object.keys(out.localeAliases).length} locale aliases, ` +
    `${Object.keys(out.regionAliases).length} region aliases`
);
