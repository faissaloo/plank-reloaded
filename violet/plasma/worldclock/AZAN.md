# Azan in Violet World Clock

The clock adapts [Azan for GNOME Shell at dc6bf17](https://github.com/faissaloo/azan-gnome-shell-extension/tree/dc6bf1703026419ea84a587cba4529cab28ef679) under GPL v3. The event engine adapts the presets, solar coordinates and shadow factors from [PrayTimes.js 2.3](https://praytimes.org/) by Hamid Zarrabi-Zadeh, LGPL v3. See the original notice in prayer.js and the included GPL-3 and LGPL-3.

## Calculation choices

The names below describe this app’s presets. The optional estimation policy is independent of the Asr shadow convention. These are software settings, not religious rulings.

| Preset | Additional shadow length at Asr | Missing twilight |
| --- | --- | --- |
| Zahiri (default) | 1 × object height, as for Shafi‘i | Leave unavailable. Never estimate. |
| Standard (Shafi‘i, Maliki, Hanbali) | 1 × object height | Optional half-night estimate |
| Hanafi | 2 × object height | Optional half-night estimate |

The additional length is measured beyond the noon shadow. Select the angle method separately. MWL defaults to 18° for Fajr and 17° for Isha. The Makkah preset supplies a fixed 90-minute Isha interval, so Zahiri leaves Isha unavailable with that preset. Use an angle method for a solar Isha time. The calculation uses a sea-level apparent horizon of −0.833°. Coordinates and weather affect accuracy. Seconds are shown to avoid rounding across minute boundaries and do not imply observational precision.

A dash means a required condition was absent. Real twilight can exist even in polar night. A missing sunset prevents Maghrib and night midpoint calculations. Solar noon and afternoon shadow times require a sun above the horizon. The geographic poles have no distinct daily transit in this model. Where enabled, an estimated time is marked ≈ and needs a real sunset and following sunrise. Imsak is ten minutes before Fajr. Night midpoint uses the following morning’s sunrise, or Fajr for Tehran. Times after the civil date carry a day marker.

The countdown considers adjacent solar days and skips missing events. Optional desktop reminders follow the featured city. They use notify-send at 15, 10 and 5 minutes before each prayer and at its start. No GNOME services or network location requests are made. Coordinates come from the city directory or manual overrides. The zone index uses the system time zone database at each event, including when the clocks change during a day. Regenerate it after installing time zone updates. Outside its range the applet falls back to the current Plasma offset.

## Hijri dates

The clock looks up the featured city’s civil date in the Saudi Umm al-Qura month starts from [HijriDate](https://github.com/dralshehri/hijridate/blob/c3eedae368d3888dc71319a1f362edc09f7c5f3c/src/hijridate/ummalqura.py) (MIT, see HijriDate-LICENSE). Each row in hijri.js preserves the published boundaries, including irregular historical months. Coverage is 1 August 1924 through 16 November 2077 inclusive (1343–1500 AH). Dates outside the table are unavailable. This civil calendar can differ from local sightings and religious proclamations. The optional global day adjustment shifts the lookup before conversion and leaves prayer times unchanged.

### Morocco

Select **Azan → Settings → Hijri calendar → Morocco**. The Moroccan civil dates follow independent month starts. The first 153 come from Chaymae Majdoubi’s records in [Manazel](https://github.com/lairgiyassir/manazel/blob/c722979703ee6373874019492eebec5277fd1202/datasets/hilal_dataset.xlsx), Muharram 1434 through Ramadan 1446. The remaining dates through Rajab 1448 come from Moroccan ministry announcements, including [Shawwal and Dhu al-Qi‘dah 1446](https://snrtnews.com/fr/article/121991), [Ramadan 1447](https://snrtnews.com/ar/article/146734), [Shawwal and Dhu al-Qi‘dah 1447](https://snrtnews.com/article/150291) and [Rajab 1448](https://snrtnews.com/ar/article/163852). When a statement identifies the 29th of the preceding month, its first day is 28 days earlier.

The widget operates offline. In Morocco mode, enter each subsequent [announced start](https://www.habous.gov.ma/) by choosing the corresponding date in Settings. The choices become available within two days of the displayed city's date. Undo removes the last manual entry. The widget shows only the first 29 days of the last known month until the next announcement establishes its length. Selection and entries persist per widget. Both calendars use the featured city's civil midnight.
