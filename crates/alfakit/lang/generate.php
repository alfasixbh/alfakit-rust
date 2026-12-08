<?php

/*
 * Converts AlfaKit's PHP language files into the JSON this crate embeds:
 *
 *   lang/<locale>.json   {"<group>": {...lines}} for every file of the `alfakit::` namespace
 *                        (English from packages/alfakit/resources/lang/en, the other languages
 *                        from packages/translations/lang/<locale>)
 *   lang/locales.json    {"<code>": {"label", "direction", "firstDayOfWeek"}} from ICU, so the
 *                        crate needs no ICU of its own
 *
 * Run it again after the PHP strings change:
 *
 *   ALFAKIT_PATH=~/Herd/alfakit php crates/alfakit/lang/generate.php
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

echo 'Wrote '.count($sources)." languages to {$out}\n";
