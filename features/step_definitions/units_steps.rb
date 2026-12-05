# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
When("I type {string} as the plane vector") do |text|
  @initial_hash ||= doc.state_hash
  @error = capture_api_error { doc.active_plane.pov_text = text }
end

When(/^I enter the length "(.+)" with the default unit "(.+)"$/) do |text, unit|
  @error = capture_api_error { @mm = SketchLinux::Units.parse(text, unit: unit) }
end

Then("the length should be {float} mm") do |mm|
  expect(@error).to be_nil
  expect(@mm).to be_within(1e-9).of(mm)
end

When(/^I format (\S+) mm in "(.+)" for the "(.+)" language$/) do |mm, unit, language|
  @text = SketchLinux::Units.format(Float(mm), unit: unit, decimals: 2, locale: language)
end

Then(/^the text should be "(.+)"$/) do |text|
  expect(@text).to eq(text)
end
