<?php

/*
 * Carbon's own output for the date formatting `format/date.rs` ports, in every language
 * AlfaKit ships (crates/alfakit/lang/locales.json), written to carbon.json:
 *
 *   ALFAKIT_PATH=~/Herd/alfakit php crates/alfakit/tests/fixtures/dates/generate.php
 *
 * Each case is [locale, kind, input, expected]: kind `translated` is translatedFormat(input),
 * `iso` is isoFormat(input), both for the dates in DATES (stored in UTC, shown in
 * Asia/Dubai); `relative` is diffForHumans() of the date `input` (UTC) with now frozen at NOW.
 */

declare(strict_types=1);

use Carbon\Carbon;

$root = rtrim((string) (getenv('ALFAKIT_PATH') ?: getenv('HOME').'/Herd/alfakit'), '/');
require "{$root}/vendor/autoload.php";

const NOW = '2026-12-08 12:00:00';
const DATES = ['2026-03-02 22:30:00', '2026-01-05 13:05:09', '2026-08-15 09:00:00', '2026-11-22 18:45:00'];

$locales = array_keys(json_decode((string) file_get_contents(__DIR__.'/../../../lang/locales.json'), true));
$translated = ['M j, Y', 'M j, Y H:i', 'l jS F Y g:i A', 'F Y', 'j F Y', 'D, d M y a', 'H:i'];
$iso = ['L', 'LL', 'LLL', 'LLLL', 'l', 'll', 'lll', 'llll', 'LT', 'LTS', 'dddd D MMMM YYYY', 'Do MMMM', 'MMMM YYYY', 'Mo dd', 'ddd, MMM D', '[в] dddd'];
$relative = ['2026-12-08 11:59:25', '2026-12-08 11:59:59', '2026-12-08 11:00:00', '2026-12-08 09:00:00', '2026-12-07 12:00:00', '2026-12-06 12:00:00', '2026-12-03 12:00:00', '2026-11-24 12:00:00', '2026-10-08 12:00:00', '2025-12-08 12:00:00', '2023-12-08 12:00:00', '2014-12-08 12:00:00', '2026-12-08 12:00:00', '2026-12-08 13:00:00', '2026-12-20 12:00:00', '2027-02-08 12:00:00', '2031-12-08 12:00:00'];
$cases = [];

foreach ($locales as $locale) {
    foreach (DATES as $stored) {
        $date = Carbon::parse($stored, 'UTC')->setTimezone('Asia/Dubai')->locale($locale);

        foreach ($translated as $format) {
            $cases[] = [$locale, 'translated', $stored, $format, $date->translatedFormat($format)];
        }

        foreach ($iso as $format) {
            $cases[] = [$locale, 'iso', $stored, $format, $date->isoFormat($format)];
        }
    }

    Carbon::setTestNow(Carbon::parse(NOW, 'UTC'));

    foreach ($relative as $stored) {
        $cases[] = [$locale, 'relative', $stored, NOW, Carbon::parse($stored, 'UTC')->locale($locale)->diffForHumans()];
    }

    Carbon::setTestNow();
}

$lines = array_map(static fn (array $case): string => json_encode($case, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), $cases);
file_put_contents(__DIR__.'/carbon.json', "[\n".implode(",\n", $lines)."\n]\n");

echo 'Wrote '.count($cases)." cases\n";
