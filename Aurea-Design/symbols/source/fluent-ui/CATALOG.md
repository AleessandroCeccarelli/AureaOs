# Fluent UI System Icons — AureaOS source catalogue

AureaOS source catalogue for the Microsoft Fluent UI System Icons collection.

## Conventions

- Preferred base size: 24 px where the official asset exists.
- Variants: `regular` for standard actions/navigation; `filled` for selected, active, or emphasized states.
- Preserve upstream artwork and filenames. Do not redraw or synthesize missing variants.
- Use accessible labels on icon-only controls; the SVG itself is not a substitute for an accessible control name.
- Use symbols only when they accurately represent the underlying feature and its real availability/state.
- Upstream source: https://github.com/microsoft/fluentui-system-icons
- License: MIT; see [LICENSE](LICENSE).

## Catalogue

| Area | Symbols |
|---|---|
| Application and navigation | App Store, Apps, Apps List, Grid, Home, Search, Settings, More Horizontal, More Vertical |
| Navigation and movement | Arrow Clockwise, Arrow Forward, Arrow Left, Arrow Right, Arrow Redo, Arrow Reply, Arrow Sync, Arrow Undo, Chevron Down, Chevron Up, Chevron Left, Chevron Right |
| Window management | Desktop, Laptop, Tablet, Phone, Window, Maximize, Arrow Maximize, Arrow Minimize |
| Actions and editing | Add, Subtract, Dismiss, Checkmark, Edit, Delete, Copy, Cut, Save, Share, Link, Print |
| Files and documents | Archive, Document, Document Add, Document Arrow Down, Document Arrow Up, Document Copy, Document Search, Document Text, Folder, Folder Add, Folder Open, Hard Drive, Notepad |
| Clipboard and media | Clipboard, Clipboard Paste, Image, Video, Camera, Play, Pause, Stop |
| Accessibility and input | Accessibility, Keyboard, Pen, Scan, Zoom In, Zoom Out |
| Connectivity and devices | Airplane, Bluetooth, Bluetooth Searching, Network Check, USB, USB Plug, WiFi 2 |
| Power and audio | Battery 0, Battery 1, Battery Saver, Battery Warning, Power, Headphones, Speaker 2, Speaker Mute, Mic |
| Security and identity | Alert Off, Eye, Fingerprint, Key, Lock Closed, Lock Open, Person, People, Shield, Shield Checkmark, Sign Out |
| Time and planning | Calendar, Calendar Month, Clock |
| Communication and location | Chat, Mail, Globe, Location, Map |
| Status and feedback | Alert, Checkmark Circle, Info, Question, Warning, Emoji |
| Appearance and personalization | Brightness High, Weather Moon, Weather Sunny, Weather Cloudy, Star, Heart, Bookmark, Tag |
| Developer and system data | Bug, Code, Database, Filter |
| Storefront | Cart |

## Source fidelity note

The Airplane regular SVG currently in this directory is a project reconstruction, not an upstream Microsoft asset. The filled Airplane SVG is the upstream asset. Do not treat the reconstructed regular variant as official Fluent artwork.

The catalogue is an asset inventory, not a claim that every icon is already connected to a live AureaOS feature. The application must still expose truthful state and accessible names.
