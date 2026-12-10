<?php

/*
 * Converts AlfaKit's PHP language files into the JSON this crate embeds:
 *
 *   lang/<locale>.json   {"<group>": {...lines}} for every file of the `alfakit::` namespace
 *                        (English from packages/alfakit/resources/lang/en, the other languages
 *                        from packages/translations/lang/<locale>)
 *   lang/locales.json    {"<code>": {"label", "direction", "firstDayOfWeek"}} from ICU, so the
 *                        crate needs no ICU of its own
 *   lang/dates.json      {"<code>": {...}} Carbon's month and day names, meridiems, ordinals,
 *                        `isoFormat()` long formats and `diffForHumans()` lines for each
 *                        language (`format/date.rs`), read from Carbon in AlfaKit's vendor
 *                        directory with Carbon's own closures already evaluated
 *   lang/validation/<locale>.json
 *                        {"required": "…", "max.string": "…"} Laravel's validation messages for
 *                        every language AlfaKit ships except English, from Laravel Lang
 *                        (laravel-lang/lang, MIT, see lang/validation/LICENSE): the lines of
 *                        `locales/<locale>/php.json` whose keys are in Laravel's own
 *                        `validation.php` (`source/framework/13.x`), without `attributes` and
 *                        `custom`. They are what `php artisan lang:add <locale>` publishes into
 *                        an app's `lang/<locale>/validation.php`, which PHP AlfaKit's messages
 *                        come from (`validation_messages.rs`). English stays Laravel Rust's own
 *                        messages.
 *
 * Run it again after the PHP strings change:
 *
 *   ALFAKIT_PATH=~/Herd/alfakit php crates/alfakit/lang/generate.php
 *
 * and, to refresh the validation messages, point LARAVEL_LANG_PATH at an installed
 * laravel-lang/lang (any app's vendor/laravel-lang/lang after `composer require
 * laravel-lang/common --dev`):
 *
 *   ALFAKIT_PATH=~/Herd/alfakit LARAVEL_LANG_PATH=/path/to/vendor/laravel-lang/lang php crates/alfakit/lang/generate.php
 */

declare(strict_types=1);

$root = rtrim((string) (getenv('ALFAKIT_PATH') ?: getenv('HOME').'/Herd/alfakit'), '/');
$out = __DIR__;

$sources = ['en' => "{$root}/packages/alfakit/resources/lang/en"];

foreach (glob("{$root}/packages/translations/lang/*", GLOB_ONLYDIR) ?: [] as $dir) {
    $sources[basename($dir)] = $dir;
}

if (! is_dir($sources['en'])) {
    fwrite(STDERR, "AlfaKit not found at {$root} (set ALFAKIT_PATH)\n");
    exit(1);
}

ksort($sources);

$flags = JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES;
$locales = [];

foreach ($sources as $locale => $dir) {
    $groups = [];

    foreach (glob("{$dir}/*.php") ?: [] as $file) {
        $lines = require $file;
        $groups[basename($file, '.php')] = $lines;
    }

    ksort($groups);
    file_put_contents("{$out}/{$locale}.json", json_encode($groups, $flags)."\n");

    $code = str_replace('-', '_', $locale);
    $label = class_exists(Locale::class) ? Locale::getDisplayName($code, $code) : $code;
    $first = class_exists(IntlCalendar::class) ? IntlCalendar::createInstance(null, $code)->getFirstDayOfWeek() - 1 : 1;
    $language = explode('_', $code)[0];

    $locales[$code] = [
        'label' => function_exists('mb_convert_case') ? mb_strtoupper(mb_substr($label, 0, 1)).mb_substr($label, 1) : $label,
        'direction' => in_array($language, ['ar', 'fa', 'he', 'ur', 'ps', 'sd', 'ug', 'yi', 'dv', 'ckb'], true) ? 'rtl' : 'ltr',
        'firstDayOfWeek' => $first,
    ];
}

file_put_contents("{$out}/locales.json", json_encode($locales, $flags)."\n");

require "{$root}/vendor/autoload.php";

$dates = [];

foreach (array_keys($locales) as $code) {
    $dates[$code] = carbonDates($code);
}

file_put_contents("{$out}/dates.json", json_encode($dates, $flags)."\n");

echo 'Wrote '.count($sources)." languages to {$out}\n";

$laravelLang = rtrim((string) getenv('LARAVEL_LANG_PATH'), '/');

if ($laravelLang === '') {
    echo "LARAVEL_LANG_PATH not set: validation messages left as they are\n";
} else {
    writeValidationMessages($laravelLang, array_keys($sources), $out, $flags);
}

/**
 * Laravel Lang's validation lines for each language but English (`lang/validation/<locale>.json`).
 *
 * @param  list<string>  $locales
 */
function writeValidationMessages(string $laravelLang, array $locales, string $out, int $flags): void
{
    $english = "{$laravelLang}/source/framework/13.x/validation.php";

    if (! is_file($english)) {
        fwrite(STDERR, "Laravel Lang not found at {$laravelLang} (no {$english})\n");
        exit(1);
    }

    $keys = validationKeys(require $english);
    $version = 'unknown';
    $installed = dirname($laravelLang, 2).'/composer/installed.json';

    if (is_file($installed)) {
        $packages = json_decode((string) file_get_contents($installed), true);

        foreach ($packages['packages'] ?? $packages as $package) {
            if (($package['name'] ?? '') === 'laravel-lang/lang') {
                $version = $package['version'];
            }
        }
    }

    @mkdir("{$out}/validation");
    $written = 0;

    foreach ($locales as $locale) {
        if ($locale === 'en') {
            continue;
        }

        $file = "{$laravelLang}/locales/{$locale}/php.json";

        if (! is_file($file)) {
            fwrite(STDERR, "Laravel Lang has no {$locale}: its validation messages stay English\n");
            continue;
        }

        $lines = array_intersect_key(json_decode((string) file_get_contents($file), true), $keys);
        ksort($lines);
        file_put_contents("{$out}/validation/{$locale}.json", json_encode($lines, $flags)."\n");
        $written++;
    }

    copy("{$laravelLang}/LICENSE", "{$out}/validation/LICENSE");

    echo "Wrote validation messages of {$written} languages from laravel-lang/lang {$version}\n";
}

/**
 * The keys of Laravel's `validation.php`, nested ones dotted (`max.string`), without
 * `attributes` and `custom`.
 *
 * @return array<string, true>
 */
function validationKeys(array $lines, string $prefix = ''): array
{
    $keys = [];

    foreach ($lines as $key => $line) {
        if ($prefix === '' && in_array($key, ['attributes', 'custom'], true)) {
            continue;
        }

        if (is_array($line)) {
            $keys += validationKeys($line, "{$prefix}{$key}.");
        } else {
            $keys["{$prefix}{$key}"] = true;
        }
    }

    return $keys;
}

/**
 * What `format/date.rs` needs to write dates like Carbon in one language. Arrays of day names
 * start on Sunday. `*Standalone` names are the nominative forms a language uses when the day
 * number is not next to the month (Russian); `monthsAfterDay` / `weekdaysAfterPreposition`
 * say that the language picks between the forms with Carbon's only regular expressions of that
 * kind (checked here, so a new one fails loudly instead of being ignored).
 *
 * @return array<string, mixed>
 */
function carbonDates(string $code): array
{
    $date = Carbon\CarbonImmutable::create(2026, 1, 1, 0, 0, 0, 'UTC')->locale($code);
    $messages = $date->getLocalTranslator()->getMessages($code);
    $message = static fn (string $key): mixed => $messages[$key] ?? null;
    $names = static function (string $key) use ($message, $code): array {
        $names = $message($key);

        if (! is_array($names)) {
            throw new RuntimeException("Carbon's {$key} for {$code} is not a list");
        }

        return array_values($names);
    };

    $data = [
        'months' => $names('months'),
        'monthsShort' => $names('months_short'),
        'weekdays' => $names('weekdays'),
        'weekdaysShort' => $names('weekdays_short'),
        'weekdaysMin' => $names('weekdays_min'),
    ];

    $monthsRegexp = $message('months_regexp');
    $weekdaysRegexp = $message('weekdays_regexp');

    if (is_string($monthsRegexp)) {
        if ($monthsRegexp !== '/(DD?o?\.?(\[[^\[\]]*\]|\s)+MMMM?|L{2,4}|l{2,4})/') {
            throw new RuntimeException("Unknown months_regexp for {$code}: {$monthsRegexp}");
        }

        $data['monthsAfterDay'] = true;

        foreach (['months', 'months_short'] as $key) {
            if (is_array($message("{$key}_standalone"))) {
                $data[lcfirst(str_replace('_', '', ucwords($key, '_'))).'Standalone'] = $names("{$key}_standalone");
            }
        }
    }

    if (is_string($weekdaysRegexp)) {
        if ($weekdaysRegexp !== '/\[\s*(В|в)\s*((?:прошлую|следующую|эту)\s*)?\]\s*dddd/') {
            throw new RuntimeException("Unknown weekdays_regexp for {$code}: {$weekdaysRegexp}");
        }

        $data['weekdaysAfterPreposition'] = true;

        foreach (['weekdays', 'weekdays_short', 'weekdays_min'] as $key) {
            if (is_array($message("{$key}_standalone"))) {
                $data[lcfirst(str_replace('_', '', ucwords($key, '_'))).'Standalone'] = $names("{$key}_standalone");
            }
        }
    }

    // Languages that write numbers in their own digits in some formats (`OD`, `OY`…).
    if (is_array($message('alt_numbers'))) {
        $data['altNumbers'] = array_values($names('alt_numbers'));
        $data['altNumbersPow'] = is_array($message('alt_numbers_pow')) ? (object) $message('alt_numbers_pow') : new stdClass;
    }

    foreach (range(0, 23) as $hour) {
        $data['meridiem'][] = $date->setTime($hour, 0)->isoFormat('A');
        $data['meridiemLower'][] = $date->setTime($hour, 0)->isoFormat('a');
    }

    foreach (range(1, 31) as $day) {
        $data['dayOrdinals'][] = $date->setDate(2026, 1, $day)->isoFormat('Do');
    }

    foreach (range(1, 12) as $month) {
        $data['monthOrdinals'][] = $date->setDate(2026, $month, 1)->isoFormat('Mo');
    }

    $formats = $date->getIsoFormats();

    foreach ($formats as $token => $format) {
        // As Carbon's isoFormat() does for a missing lower-case format.
        $data['formats'][$token] = $format ?? (string) preg_replace_callback('/MMMM|MM|DD|dddd/', static fn ($code) => mb_substr($code[0], 1), $formats[strtoupper($token)] ?? '');
    }

    // diffForHumans(): each unit's plural line (its `<unit>_ago` / `<unit>_from_now` variant
    // when the language has one, as German's dative) with `ago` / `from_now` already applied
    // to every form (some languages change the unit's case there), conditions kept, and
    // `:optional-space` filled in as CarbonInterval::forHumans() does.
    $list = $message('list');
    $space = ((is_array($list) ? ($list[0] ?? null) : $list) ?? ' ') === '' ? '' : ' ';

    foreach (['year', 'month', 'week', 'day', 'hour', 'minute', 'second'] as $unit) {
        foreach (['past' => 'ago', 'future' => 'from_now'] as $direction => $key) {
            $line = $message("{$unit}_{$key}") ?? $message($unit);

            if (! is_string($line)) {
                throw new RuntimeException("Carbon's {$unit} for {$code} is not a line");
            }

            $line = str_replace(':optional-space', $space, $line);
            $wrap = $message($key);
            $forms = array_map(static function (string $form) use ($wrap): string {
                preg_match('/^(\s*[\{\[][^\}\]]*[\}\]])?(.*)$/s', $form, $parts);
                // A closure may look at the text (Italian: `tra 2 mesi`, `in un mese`): give it
                // a number where the count goes, then put `:count` back.
                $digit = (string) (array_values(array_diff(['7', '8', '9', '6', '5'], str_split($parts[2])))[0] ?? '7');
                $text = $wrap instanceof Closure ? str_replace($digit, ':count', $wrap(str_replace(':count', $digit, $parts[2]))) : str_replace(':time', $parts[2], (string) $wrap);

                return $parts[1].$text;
            }, explode('|', $line));

            $data['relative'][$unit][$direction] = str_replace(':optional-space', $space, implode('|', $forms));
        }
    }

    return $data;
}
