# Loads what Omarchy's perl loads, and names the files that took. pack.ps1 runs it with the perl it packs.
# Omarchy: shell/plugins/clipboard/capture.sh (Encode, JSON::PP) and shell/services/scan-plugins. Ours: flock.
use strict; use warnings;
use Encode qw(decode FB_CROAK LEAVE_SRC);
use JSON::PP qw(encode_json);
# Each of these loads something more the first time.
my $text = decode("UTF-8", "a\xc3\xa9");
$text .= decode("UTF-16", "\xFF\xFEa\0", FB_CROAK | LEAVE_SRC);
$text .= decode($_, "a\0", FB_CROAK | LEAVE_SRC) for "UTF-16LE", "UTF-16BE";
encode_json({ text => $text, list => [ 1, "x" ] });
print "$_\n" for values %INC, @DynaLoader::dl_shared_objects;
