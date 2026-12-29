// Turns the language files of Moment.js into src/formatting/languages/languages.json, and writes checks.json beside it, with
// a checksum for each language of what Moment.js writes. The tests compare the app with those.
//
// usage: node generate.js <unpacked moment package> <src/formatting/languages>
//
// Two things are different from Moment.js on purpose:
// - Digits stay 0 to 9. Moment.js writes those of the language in Arabic, Hindi and others, which a query cannot use.
// - A few Turkic ordinals that Moment.js writes as "NaN" are filled in.
const fs = require('fs'), path = require('path');
const root = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]);
const moment = require(path.join(root, 'moment.js'));
for (const file of fs.readdirSync(path.join(root, 'locale')).sort()) require(path.join(root, 'locale', file));

// Codes that Moment.js uses in a way of its own, and names that Node.js does not know.
const CODES = { en: 'en-US', sr: 'sr-Latn', uz: 'uz-Cyrl', ku: 'ckb', 'ku-kmr': 'kmr' };
const NAMES = {
  dv: ['ދިވެހި', 'Dhivehi'], 'oc-lnc': ['Occitan (lengadocian)', 'Occitan (Languedocien)'], tlh: ['tlhIngan Hol', 'Klingon'],
  tzl: ['Talossan', 'Talossan'], tet: ['Tetun', 'Tetum'], ss: ['siSwati', 'Swazi'], bi: ['Bislama', 'Bislama'],
  me: ['crnogorski', 'Montenegrin'], 'gom-deva': ['कोंकणी (देवनागरी)', 'Konkani (Devanagari)'], 'gom-latn': ['Konknni (Latin)', 'Konkani (Latin)'],
  cv: ['чӑваш', 'Chuvash'], 'tzm-latn': ['Tamaziɣt (Latin)', 'Central Atlas Tamazight (Latin)'], tzm: ['ⵜⴰⵎⴰⵣⵉⵖⵜ', 'Central Atlas Tamazight'],
  'tl-ph': ['Tagalog (Pilipinas)', 'Tagalog (Philippines)'], 'ku-kmr': ['kurdî (kurmancî)', 'Northern Kurdish'], ku: ['کوردیی ناوەندی', 'Central Kurdish'],
};
const DAY = /D[oD]?(\[[^\[\]]*\]|\s)+MMMM?/;
const SKIP = ['x-pseudo']; // Only meant for testing.
const ORDINAL_40 = { tr: "'ıncı", az: '-cı', tk: "'ynjy" };

function codeOf(moment) {
  if (CODES[moment]) return CODES[moment];
  return moment.split('-').map((part, i) => i === 0 ? part : part.length === 2 ? part.toUpperCase()
    : part.length === 4 ? part[0].toUpperCase() + part.slice(1) : part).join('-');
}
function nameOf(id) {
  if (NAMES[id]) return NAMES[id];
  const tag = codeOf(id), options = { type: 'language', languageDisplay: 'standard' };
  if (!Intl.DisplayNames.supportedLocalesOf([tag]).length) throw new Error('no name for ' + id);
  return [new Intl.DisplayNames([tag], options).of(tag), new Intl.DisplayNames(['en'], options).of(tag)];
}
const capital = (text, code) => code === 'ka' ? text : text[0].toLocaleUpperCase(code.split('-')[0]) + text.slice(1);
const source = regex => regex.source;
const at = month => moment([2024, month, 1]);
const onDay = day => moment([2023, 0, 1 + day]); // 2023-01-01 was a Sunday.

function ordinals(id, data) {
  const plain = data.ordinal.bind(data);
  data.ordinal = (number, period) => {
    const text = String(plain(number, period));
    return text === 'NaN' ? number + ORDINAL_40[id] : text;
  };
  const groups = new Map();
  for (const [period, last] of [['Q', 4], ['M', 12], ['D', 31], ['DDD', 366], ['d', 6], ['w', 53], ['W', 53]]) {
    const forms = {};
    for (let number = period === 'd' ? 0 : 1; number <= last; number++) {
      const text = data.ordinal(number, period);
      if (!text.includes(String(number)) || text.includes('undefined')) throw new Error(`${id} ${period} ${number}: ${text}`);
      (forms[text.replace(String(number), '{}')] ??= []).push(number);
    }
    const usual = Object.keys(forms).sort((a, b) => forms[b].length - forms[a].length)[0];
    const { [usual]: _, ...other } = forms;
    const key = JSON.stringify([usual, other]);
    groups.has(key) ? groups.get(key).for.push(period) : groups.set(key, { for: [period], usual, other });
  }
  return [...groups.values()];
}
/** Names that depend on what is around them in the pattern. */
function forms(data, key) {
  const given = data._config[key], id = data._abbr;
  const list = (format) => key.startsWith('months')
    ? Array.from({ length: 12 }, (_, month) => data[key](at(month), format))
    : Array.from({ length: 7 }, (_, day) => data[key](onDay(day), format));
  const token = { months: 'MMMM', monthsShort: 'MMM', weekdays: 'dddd', weekdaysShort: 'ddd', weekdaysMin: 'dd' }[key];
  const usual = list(token);
  let when = [];
  if (Array.isArray(given)) return { usual };
  if (typeof given === 'object') {
    const regex = key === 'monthsShort' ? DAY : given.isFormat || (key === 'months' ? DAY : null);
    return { usual: given.standalone, when: [{ like: source(regex), names: given.format }] };
  }
  // A D before the first MMMM.
  if (id === 'el') when = [['^(?:M{0,3}[^M])*?M{0,3}D', 'D MMMM']];
  else if (id === 'pl') when = [['D MMMM', 'D MMMM']];
  else if (id === 'uk') when = [['(\\[[ВвУу]\\]) ?dddd', '[в] dddd'], ['\\[?(?:минулої|наступної)? ?\\] ?dddd', '[x] dddd']];
  else if (key === 'monthsShort' && /-MMM-/.test(String(given))) when = [['-MMM-', '-MMM-']];
  else throw new Error(`${id}.${key} is a function`);
  return { usual, when: when.map(([like, sample]) => ({ like, names: list(sample) })) };
}
function halves(data) {
  const all = [];
  for (let minute = 0; minute < 1440; minute++) {
    const [hour, rest] = [Math.floor(minute / 60), minute % 60];
    const [upper, lower] = [data.meridiem(hour, rest, false), data.meridiem(hour, rest, true)];
    const last = all[all.length - 1];
    if (!last || last[1] !== upper || last[2] !== lower) all.push([minute, upper, lower]);
  }
  return all;
}

const PATTERNS = ['MMM MMMM', 'D MMMM YYYY', 'D MMM YYYY', 'DD-MMM-YYYY', 'MMMM D', 'MMM D', 'D. MMMM', 'Do MMMM', 'D [de] MMMM', 'MMMM [x] D',
  'dddd ddd dd', 'dddd HH:mm', '[в] dddd', '[У] dddd', '[x] dddd', 'dddd, D MMMM', 'Qo Mo Do DDDo do wo Wo', 'A a h:mm A', 'H:mm a',
  'L', 'LT', 'LTS', 'LL', 'LLL', 'LLLL', 'l', 'll', 'lll', 'llll', 'w ww gg gggg e E W GGGG', 'Y'.repeat(4) + '-MM-DD HH:mm:ss'];
const MOMENTS = [];
for (let i = 0; i < 40; i++) MOMENTS.push([2018 + i % 11, (i * 5) % 12, 1 + (i * 7) % 28, (i * 7) % 24, (i * 13) % 60, (i * 17) % 60]);
MOMENTS.push([2024, 1, 29, 0, 0, 0], [2026, 11, 31, 12, 0, 0], [2027, 0, 1, 11, 30, 5], [2020, 11, 31, 23, 59, 59], [2021, 0, 3, 12, 30, 0], [2024, 10, 30, 4, 5, 6]);

function checksum(text) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(text, 'utf8')) hash = ((hash ^ BigInt(byte)) * 0x100000001b3n) & 0xffffffffffffffffn;
  return hash.toString(16).padStart(16, '0');
}

const languages = [], checks = {}, texts = [];
for (const id of moment.locales().filter(id => !SKIP.includes(id))) {
  const data = moment.localeData(id), code = codeOf(id), [name, english] = nameOf(id);
  data.postformat = text => text;
  const written = ordinals(id, data);
  const formats = {};
  for (const key of ['L', 'LT', 'LTS', 'LL', 'LLL', 'LLLL', 'l', 'll', 'lll', 'llll']) formats[key] = data.longDateFormat(key);
  languages.push({
    code, name: capital(name, code), english,
    months: forms(data, 'months'), monthsShort: forms(data, 'monthsShort'), weekdays: forms(data, 'weekdays'),
    weekdaysShort: forms(data, 'weekdaysShort').usual, weekdaysMin: forms(data, 'weekdaysMin').usual,
    formats, ordinals: written, halves: halves(data), week: [data._week.dow, data._week.doy],
  });
  const lines = MOMENTS.flatMap(m => PATTERNS.map(p => moment(m).locale(id).format(p)));
  checks[code] = checksum(lines.join('\n'));
  texts.push(...lines.map((line, i) => `${code}\t${PATTERNS[i % PATTERNS.length]}\t${line}`));
}
languages.sort((a, b) => a.english < b.english ? -1 : 1);
fs.writeFileSync(path.join(out, 'languages.json'), '[\n' + languages.map(l => JSON.stringify(l)).join(',\n') + '\n]\n');
fs.writeFileSync(path.join(out, 'checks.json'), JSON.stringify({ patterns: PATTERNS, moments: MOMENTS.map(([y, m, ...rest]) => [y, m + 1, ...rest]), checksums: checks }, null, 1) + '\n');
if (process.argv[4]) fs.writeFileSync(process.argv[4], texts.join('\n') + '\n');
console.log(`${languages.length} languages`);
