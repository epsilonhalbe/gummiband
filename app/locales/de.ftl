# Deutsch. Siehe en.ftl für die Schlüssel und Variablen.
# Wortwahl: Check-in = Eintrag (Verb: abhaken), Tracker = Wert,
# Kadenz = Rhythmus, Stufe = Mini/Plus/Elite. Anrede: du.

## Navigation

nav-habits = Gewohnheiten
nav-overview = Übersicht

## Core words

cadence-daily = Täglich
cadence-weekly = Wöchentlich
cadence-monthly = Monatlich
level-mini = Mini
level-plus = Plus
level-elite = Elite
range-30-days = 30 Tage
range-90-days = 90 Tage
range-all = Alle

## Dates

# "16. Nov."
date-day-month = { $day }. { $month }
# "Mo., 16. Nov."
date-weekday-day = { $weekday }, { $date }
# "KW 47"
date-week-short = KW { $week }
# "KW 47, ab Mo., 16. Nov."
date-week-from = KW { $week }, ab { $date }
# "November 2026"
date-month-year = { $month } { $year }
# "Nov. 2026"
date-month-year-short = { $month } { $year }

## Symbols, as a screen reader says them

marker-mini = Mini
marker-plus = Plus
marker-elite = Elite
marker-missed = verpasst
marker-pending = offen
marker-future = später
marker-gap = inaktiv

## Habits screen

habits-empty = Noch keine { $cadence ->
        [daily] täglichen
        [weekly] wöchentlichen
       *[monthly] monatlichen
    } Gewohnheiten. Tippe auf +, um eine anzulegen.
habits-ended = Beendete Gewohnheiten ({ $count })
habits-create = Gewohnheit anlegen
habits-reactivate = Reaktivieren
habits-reactivate-label = { $title } reaktivieren
habits-edit = Bearbeiten
habits-edit-label = Gewohnheit bearbeiten
status-achieved = Erreicht
status-abandoned = Aufgegeben

## Streak badge

streak-at-risk = { $count } in Gefahr
streak-label = Serie { $count }
streak-label-at-risk = Serie { $count }, in Gefahr
streak-label-broken = Serie gerissen

## Ending a habit

end-achieved = Erreicht
end-abandon = Aufgeben
end-achieved-question = „{ $title }“ als erreicht markieren?
end-abandon-question = „{ $title }“ aufgeben?
end-consequence = Heute lässt sich dann nichts mehr abhaken. Unter „Beendete Gewohnheiten“ kannst du sie später reaktivieren.
end-cancel = Abbrechen

## Check-in panel

check-in-close = Schließen
check-in-clear = Eintrag löschen
check-in-less = Weniger
check-in-more = Mehr
check-in-done = Fertig
check-in-enter-value = Trag { $tracker } ein, um abzuhaken.
check-in-not-a-number = Gib eine Zahl ein, etwa { $example }.
check-in-target = Ziel { $target } { $since }
version-log-value = { $tracker } eintragen
version-tracker-badge = Wert
target-hit = Ziel erreicht
target-not-hit = nicht erreicht
target-since = seit { $start }

## Wizard

wizard-new-title = Neue Gewohnheit
wizard-edit-title = Gewohnheit bearbeiten
wizard-step-basics = Grundlagen
wizard-step-cadence = Rhythmus
wizard-step-versions = Versionen
wizard-title = Titel
wizard-why = Warum: Wofür ist diese Gewohnheit?
wizard-what = Was: Was wirst du tun?
wizard-if-not = Wenn nicht: das Schlimmste, was passieren kann, wenn du diese Gewohnheit nicht machst
wizard-cadence-fixed = Der Rhythmus wird einmal gewählt, beim Anlegen der Gewohnheit.
wizard-track-value = Einen Wert erfassen (Gewicht, Seiten, …)
wizard-tracker-name = Name, z. B. Gewicht
wizard-tracker-unit = Einheit, z. B. kg
wizard-tracker-name-placeholder = <Name des Werts>
wizard-unit-locked = Die Einheit ist gesperrt, weil schon Werte eingetragen sind. Lösche diese Einträge, um sie zu ändern. Der Name bleibt änderbar.
wizard-log-value-hint = Den Wert einzutragen zählt als Mini. Diese Version folgt dem Namen des Werts und verschwindet mit ihm.
wizard-version-placeholder = { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }-Version
wizard-add-version = { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }-Version hinzufügen
wizard-delete = Löschen
wizard-cancel = Abbrechen
wizard-back = Zurück
wizard-next = Weiter
wizard-save = Speichern

## Targets in the wizard

target-set = Ein Ziel setzen
target-set-new = Neues Ziel setzen…
target-at-least = ≥ mindestens
target-at-most = ≤ höchstens
target-value = Zielwert
target-current = Ziel:
target-undo = Rückgängig
target-remove = Entfernen
target-locked-hint = Dieses Ziel begann in einem früheren Zeitraum und lässt sich nicht entfernen. Setze ein neues, um es ab jetzt zu ändern.
target-new-hint = Gilt ab diesem Zeitraum und ändert keine früheren. Ersetzt das aktuelle Ziel, falls es in diesem Zeitraum begann.
target-history = Verlauf ({ $count })
target-locked-badge = gesperrt

## Overview

progress-empty = Noch keine aktiven Gewohnheiten.
progress-missed = { $count } verpasst
progress-lane = Zeile { $lane }
progress-point = { $title }: { $lane } an Tag { $day }
value-chart-target = Ziel { $target }
value-chart-empty = Keine Werte in diesem Zeitraum.
value-chart-point = { $value } an Tag { $day }
value-chart-missed = verpasst an Tag { $day }
readout-archived-version = { $version } (archivierte Version)
readout-target = Ziel { $target }
readout-hit = erreicht
readout-not-hit = nicht erreicht
export-button = JSON exportieren
export-shared = { $bytes } Bytes JSON geteilt. Der Anfang:
export-saved = Der Export ist zu groß für das Teilen-Menü und wurde als { $name } im Ordner Downloads gespeichert ({ $bytes } Bytes). Der Anfang:
export-failed = Export fehlgeschlagen: { $detail }
export-share-title = Gummiband-Export
import-button = JSON importieren
import-done = Wiederhergestellte Gewohnheiten: { $count }
import-not-empty = Der Import funktioniert nur in einer leeren App, deshalb wurde nichts geändert. Nutze ihn bei einer frischen Installation.
import-refused = Diese Datei kann nicht importiert werden, deshalb wurde nichts geändert. Probleme:
    { $detail }
import-too-large = Die Datei ist zu groß zum Importieren ({ $size } KB, Grenze { $limit } KB). Es wurde nichts geändert.
import-unreadable = Die Datei konnte nicht gelesen werden. Es wurde nichts geändert.

## Licenses, in the Overview footer. The license texts stay in English.

licenses-link = Lizenzen
licenses-own = Gummiband ist freie Software: Du kannst sie unter den Bedingungen der GNU General Public License, Version 3 oder (nach deiner Wahl) jeder späteren Version, weitergeben und/oder verändern. Sie wird ohne jede Gewährleistung bereitgestellt. Der Quellcode liegt unter { $url }.
licenses-intro = Gummiband enthält diese Software von Dritten. Unten stehen die Lizenztexte im Original.
licenses-other = Gummiband enthält außerdem quelloffene Rust-Crates unter freizügigen Lizenzen. Unten steht jeder Lizenztext einmal, gefolgt von den Crates, für die er gilt.
licenses-crates = Quelloffene Crates

## Refusals from core

error-unknown-habit = Diese Gewohnheit gibt es nicht mehr.
error-check-in-future = Die Zukunft lässt sich noch nicht abhaken.
error-check-in-gap = Diese Gewohnheit war da nicht aktiv.
error-check-in-ended = Diese Gewohnheit ist beendet. Reaktiviere sie, um abzuhaken.
error-check-in-outside-window = Das liegt zu weit zurück, um es zu ändern.
error-unknown-version = Diese Version gehört nicht zu dieser Gewohnheit.
error-version-level-mismatch = Diese Version gehört zu einer anderen Stufe.
error-version-archived = Diese Version ist archiviert.
error-no-tracker = Diese Gewohnheit erfasst keinen Wert.
error-invalid-value = Der Wert muss eine Zahl sein.
error-value-required = Gib den Wert ein: Das Eintragen hakt ab.
error-value-only-with-log-value = Nur die Version, die den Wert einträgt, speichert einen Wert.
error-unit-locked = Die Einheit lässt sich nicht mehr ändern, sobald ein Wert eingetragen ist.
error-tracker-has-values = Ein Wert mit Einträgen lässt sich nicht entfernen.
error-no-target-to-remove = Es gibt kein Ziel zum Entfernen.
error-target-locked = Dieses Ziel begann in einem früheren Zeitraum und lässt sich nicht entfernen. Setze stattdessen ein neues.
error-last-active-version = Eine { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }-Version wird gebraucht: Lege eine weitere an, bevor du diese löschst.
error-log-value-version-stays = Diese Version trägt den Wert ein und bleibt, solange die Gewohnheit einen Wert erfasst.
error-not-saved = Die Änderung ließ sich nicht speichern.
error-database = Datenbankfehler: { $detail }

## Wizard form errors

form-title-missing = Eine Gewohnheit braucht einen Titel.
form-cadence-fixed = Der Rhythmus einer bestehenden Gewohnheit lässt sich nicht ändern.
form-tracker-name-missing = Der Wert braucht einen Namen.
form-tracker-unit-missing = Der Wert braucht eine Einheit.
form-target-needs-tracker = Ein Ziel braucht einen erfassten Wert.
form-target-needs-number = Ein Ziel braucht eine Zahl.
form-version-needs-text = Eine { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }-Version braucht einen Text.
form-version-missing = Lege mindestens eine { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }-Version an.
