## What and why

## Checklist
- [ ] Behaviour is described in `features/*.feature` and the Ruby steps use only the public gem
- [ ] New formulas have a `[MATH-x.y]` ID and an oracle spec in `verification/spec/`
- [ ] UI changes: mockup or screenshots (light + dark, English + Polish), HIG checklist (`design/hig-checklist.md`)
- [ ] All new UI strings are translatable and translated into Polish (`po/pl.po`)
- [ ] `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`, `bundle exec rake` and `reuse lint` pass
