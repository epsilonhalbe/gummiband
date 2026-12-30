#!/usr/bin/env bash
# Fail if app/android/AndroidManifest.xml has drifted from the manifest the
# pinned dx would generate (issue #56).
#
# dx 0.7.10 cannot set `<application>` attributes, so Dioxus.toml points
# `[application] android_manifest` at our own copy, and dx then skips its
# template entirely. After a dx upgrade the template may gain permissions,
# activities or attributes that our copy silently lacks. This check takes the
# template out of the dx binary itself (dx embeds it as a string), renders it
# for our Dioxus.toml, applies the intentional differences listed in OVERRIDES
# below, and diffs the result against our manifest, element by element and
# attribute by attribute (order and whitespace of attributes and comments do
# not matter). No build, device or network is needed.
#
# Usage: scripts/check-manifest.sh [DX_BINARY]
#   (default: the dx that mise pins, `mise where cargo:dioxus-cli`/bin/dx)
# Exit codes: 0 in step, 1 drift, 2 the check itself cannot run.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
dx="${1:-$(mise where cargo:dioxus-cli)/bin/dx}"
ours="$root/app/android/AndroidManifest.xml"

[ -f "$dx" ] || { echo "dx binary $dx missing (mise install?)" >&2; exit 2; }
[ -f "$ours" ] || { echo "$ours missing" >&2; exit 2; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

perl - "$dx" "$ours" "$tmp/dx" "$tmp/ours" <<'PERL' || exit 2
use strict;
use warnings;

# The intentional differences: element path => { attribute => value }. Each
# entry is set on dx's rendered manifest before the comparison. Change this
# list together with app/android/AndroidManifest.xml.
my %OVERRIDES = (
    'manifest/application' => {
        # JSON export is the backup (PRD section 9); keeps the SQLite file
        # and its WAL side files out of Auto Backup.
        'android:allowBackup' => 'false',
        # Our launcher icon, copied in by scripts/android-res.sh.
        'android:icon' => '@mipmap/ic_gummiband',
        # Literal display name (#57) instead of @string/app_name.
        'android:label' => 'Gummiband',
    },
    'manifest/application/activity' => {
        'android:label' => 'Gummiband',
    },
);

# Elements we add that dx's template has none of: path => canonical lines
# (as `canon` writes them), emitted just before the first element of that
# path on dx's side so the document order still matches. Keep in step with
# app/android/AndroidManifest.xml.
my %ADDITIONS = (
    # The WebView file chooser behind Import JSON (#95) must see the picker.
    'manifest/application' => [
        'manifest/queries',
        'manifest/queries/intent',
        'manifest/queries/intent/action',
        'manifest/queries/intent/action @android:name="android.intent.action.GET_CONTENT"',
        'manifest/queries/intent/data',
        'manifest/queries/intent/data @android:mimeType="*/*"',
    ],
);

# Values for the template variables, matching our Dioxus.toml: no extra
# permissions, features, raw manifest, URL schemes, app links or foreground
# service; the native library is `main`.
my %VARS = (lib_name => 'main');

my ($dx, $ours, $dx_out, $ours_out) = @ARGV;

sub slurp {
    my ($path) = @_;
    open my $fh, '<:raw', $path or die "cannot read $path: $!\n";
    local $/;
    return scalar <$fh>;
}

sub fail_setup {
    print STDERR "check-manifest: $_[0]\n";
    exit 2;
}

# 1. The template, embedded in the dx binary.
my $bin = slurp($dx);
my @templates = $bin =~ m{(<\?xml version="1\.0" encoding="utf-8"\?>\s*<manifest\b.*?</manifest>)}sg;
@templates = grep { /ANativeActivity_onCreate/ } @templates;
fail_setup("found " . scalar(@templates) . " AndroidManifest templates in $dx, expected 1; "
    . "dx changed how it embeds the template, update scripts/check-manifest.sh")
    unless @templates == 1;
my $t = $templates[0];

# 2. Render the handlebars template for our configuration.
$t =~ s/\{\{#each\s+\w+\s*\}\}.*?\{\{\/each\}\}//sg;                      # all lists empty
$t =~ s/\{\{#if\s+\w+\s*\}\}.*?\{\{else\}\}(.*?)\{\{\/if\}\}/$1/sg;       # all ifs false
$t =~ s/\{\{#if\s+\w+\s*\}\}.*?\{\{\/if\}\}//sg;
$t =~ s/\{\{\{\s*raw_manifest\s*\}\}\}//g;
$t =~ s/\{\{\s*(\w+)\s*\}\}/exists $VARS{$1} ? $VARS{$1} : "{{UNKNOWN $1}}"/ge;
fail_setup("dx's template uses constructs this check does not know: "
    . join(', ', $t =~ /(\{\{[^}]*\}\}\}?)/g) . "; update scripts/check-manifest.sh")
    if $t =~ /\{\{/;

# 3. Canonical form: one line per element (by path, in document order), then
#    its attributes sorted, one per line.
sub canon {
    my ($xml, $overrides) = @_;
    $xml =~ s/<!--.*?-->//sg;
    $xml =~ s/<\?.*?\?>//sg;
    my (@stack, @out);
    my %additions = %ADDITIONS;
    while ($xml =~ m{<(/?)([\w:.-]+)((?:\s+[\w:.-]+\s*=\s*"[^"]*")*)\s*(/?)>}g) {
        my ($close, $name, $attrs, $selfclose) = ($1, $2, $3, $4);
        if ($close) {
            my $open = pop @stack;
            die "mismatched </$name>\n" unless defined $open && $open eq $name;
            next;
        }
        push @stack, $name;
        my $path = join '/', @stack;
        my %a;
        $a{$1} = $2 while $attrs =~ /([\w:.-]+)\s*=\s*"([^"]*)"/g;
        if ($overrides && $overrides->{$path}) {
            %a = (%a, %{ $overrides->{$path} });
        }
        push @out, @{ delete $additions{$path} } if $overrides && $additions{$path};
        push @out, $path;
        push @out, "$path \@$_=\"$a{$_}\"" for sort keys %a;
        pop @stack if $selfclose;
    }
    die "unclosed <$stack[-1]>\n" if @stack;
    return join("\n", @out) . "\n";
}

sub spew {
    my ($path, $text) = @_;
    open my $fh, '>', $path or die "cannot write $path: $!\n";
    print $fh $text;
    close $fh;
}

spew($dx_out, canon($t, \%OVERRIDES));
spew($ours_out, canon(slurp($ours), undef));
PERL

if diff -u --label "dx template (+ intentional overrides)" \
  --label "app/android/AndroidManifest.xml" "$tmp/dx" "$tmp/ours"; then
  echo "ok: app/android/AndroidManifest.xml is in step with the template in $dx"
else
  cat >&2 <<'EOF'

FAIL: app/android/AndroidManifest.xml has drifted from the manifest dx would generate.
Lines with - are in dx's template (after our intentional overrides) but not in ours;
lines with + are only in ours. Port dx's changes into our manifest, or, for a new
intentional difference, add it to OVERRIDES in scripts/check-manifest.sh.
EOF
  exit 1
fi
