#!/usr/bin/env python3
"""Writes the appcast of one version: what installed copies of Chjave read.

    scripts/appcast.py --dmg dist/Chjave-0.2.0.dmg --app <Chjave.app> \\
        --url https://github.com/.../Chjave-0.2.0.dmg --signature <EdDSA> \\
        --notes dist/notes-0.2.0.md --out dist/appcast.xml

The feed lists the latest version only: Sparkle needs nothing else to update
from any older one. The notes go in as Markdown, which Sparkle 2.9 and later
shows as is. Version, build number and lowest macOS are read from the app,
so the feed cannot disagree with what it points to.

The file is then signed by Sparkle's sign_update, which writes its signature
inside: installed copies refuse a feed that is not (SURequireSignedFeed).
"""

import argparse
import os
import plistlib
import sys
from email.utils import formatdate
from xml.sax.saxutils import escape, quoteattr


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dmg", required=True)
    parser.add_argument("--app", required=True, help="the app inside the disk image")
    parser.add_argument("--url", required=True, help="where the disk image is downloaded from")
    parser.add_argument("--signature", required=True, help="the EdDSA signature of the disk image")
    parser.add_argument("--notes", required=True, help="the release notes, in Markdown")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    with open(os.path.join(args.app, "Contents", "Info.plist"), "rb") as file:
        info = plistlib.load(file)
    version = info["CFBundleShortVersionString"]
    build = info["CFBundleVersion"]
    minimum = info.get("LSMinimumSystemVersion", "15.0")
    minimum = ".".join((minimum.split(".") + ["0", "0"])[:3])

    with open(args.notes, encoding="utf-8") as file:
        notes = file.read().strip()
    if "]]>" in notes:
        sys.exit("the notes cannot contain ]]>")

    feed = f"""<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Chjave</title>
    <link>https://github.com/mindlet-app/chjave</link>
    <language>en</language>
    <item>
      <title>{escape("Chjave " + version)}</title>
      <pubDate>{formatdate(usegmt=True)}</pubDate>
      <sparkle:version>{escape(build)}</sparkle:version>
      <sparkle:shortVersionString>{escape(version)}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>{escape(minimum)}</sparkle:minimumSystemVersion>
      <description sparkle:format="markdown"><![CDATA[
{notes}
]]></description>
      <enclosure url={quoteattr(args.url)} length="{os.path.getsize(args.dmg)}" type="application/octet-stream" sparkle:edSignature={quoteattr(args.signature)}/>
    </item>
  </channel>
</rss>
"""
    with open(args.out, "w", encoding="utf-8") as file:
        file.write(feed)
    print(f"{args.out}: Chjave {version} ({build}), macOS {minimum} or later")
    return 0


if __name__ == "__main__":
    sys.exit(main())
