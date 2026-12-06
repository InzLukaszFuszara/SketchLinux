# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Selection queries (docs/selection-queries.md) and selection sets.
require "oracle/query"

When("I select by the query {string}") do |text|
  @query = text
  @error = capture_api_error { doc.selection.query(text) }
end

Then("the selection should equal the oracle's evaluation of the query") do
  expect(@error).to be_nil
  faces = doc.elements.flat_map do |body|
    body.faces.map { |f| [f, Oracle::Query.face_properties(body, f)] }
  end
  expected = faces.select { |_, props| Oracle::Query.matches?(@query, props) }.map(&:first)
  expect(expected).not_to be_empty
  expect(doc.selection.items).to match_array(expected)
end

Then("the error should point to column {int}") do |column|
  expect(@error.data["column"]).to eq(column)
end

Given("a live selection set {string} defined by the query {string}") do |name, query|
  @sets ||= {}
  @sets[name] = doc.create_selection_set(name, query: query)
  expect(@sets[name]).to be_live
end

Given("a static selection set {string} made from the selection") do |name|
  @sets ||= {}
  @sets[name] = doc.create_selection_set(name)
  expect(@sets[name]).not_to be_live
end

Given("a live selection set {string} made from the selection") do |name|
  @sets ||= {}
  @sets[name] = doc.create_selection_set(name, live: true)
end

When("I add a second box") do
  @first_top = doc.query("face.normal.z > 0.9").first
  doc.add_box(min: [60, 0, 0], size: [10, 10, 10])
  @tops = doc.query("face.normal.z > 0.9")
  expect(@tops.length).to eq(2)
end

Then("the set {string} should hold the top faces of both boxes") do |name|
  expect(@sets[name].elements).to match_array(@tops)
end

Then("the set {string} should still hold only the top face of the first box") do |name|
  expect(@sets[name].elements).to eq([@first_top])
end

When("I apply the set {string} with the operator {string}") do |name, operator|
  @sets[name].apply(operator: operator)
end
