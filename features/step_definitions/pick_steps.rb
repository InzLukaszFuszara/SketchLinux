# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Pick methods (ROADMAP §3.4, [MATH-4.3]). Region picks use pixels of an 800 × 600 view.
PICK_VIEWPORT = [800, 600].freeze

def corners(min, size)
  [0, 1].product([0, 1], [0, 1]).map { |i, j, k| [min[0] + i * size[0], min[1] + j * size[1], min[2] + k * size[2]] }
end

# Screen bounding box [[x0, y0], [x1, y1]] of world points.
def screen_box(points)
  px = points.map { |p| doc.camera.project(p, viewport: PICK_VIEWPORT) }
  xs = px.map(&:first)
  ys = px.map(&:last)
  [[xs.min, ys.min], [xs.max, ys.max]]
end

Given("the sample box and a second box beside it, seen from the top") do
  @first = doc.find(doc.load_sample("box")["body"])
  @first_box = [[0, 0, 0], [40, 30, 20]]
  @second = doc.add_box(min: [60, 0, 0], size: [40, 30, 20], name: "Second")
  doc.camera.set_view("Top")
  doc.camera.zoom(0.3, viewport: PICK_VIEWPORT)
  @a = screen_box(corners(*@first_box))
  @b = screen_box(corners([60, 0, 0], [40, 30, 20]))
  [@a, @b].flatten.each_slice(2) do |x, y|
    expect(x).to be_between(0, 800)
    expect(y).to be_between(0, 600)
  end
end

Given("only {word} can be picked") do |kinds|
  doc.selection.filter = [kinds]
end

When("I drag a rubber band from left to right over the first box and half of the second") do
  y0 = [@a[0][1], @b[0][1]].min - 5
  y1 = [@a[1][1], @b[1][1]].max + 5
  @band = [[@a[0][0] - 5, y0], [(@b[0][0] + @b[1][0]) / 2.0, y1]]
  doc.selection.region(rect: @band, viewport: PICK_VIEWPORT)
end

When("I drag the same rubber band from right to left") do
  doc.selection.region(rect: @band.reverse, viewport: PICK_VIEWPORT)
end

Then("exactly the first box should be selected") do
  expect(doc.selection.items).to eq([@first.ref])
end

Then("exactly the second box should be selected") do
  expect(doc.selection.items).to eq([@second.ref])
end

Then("exactly both boxes should be selected") do
  expect(doc.selection.items).to match_array([@first.ref, @second.ref])
end

When("I drag a rubber band from left to right around the first box") do
  doc.selection.region(rect: [[@a[0][0] - 5, @a[0][1] - 5], [@a[1][0] + 5, @a[1][1] + 5]], viewport: PICK_VIEWPORT)
end

When("I drag a small rubber band from right to left inside the top face of the first box") do
  x, y = doc.camera.project([20, 15, 20], viewport: PICK_VIEWPORT)
  doc.selection.region(rect: [[x + 3, y + 3], [x - 3, y - 3]], viewport: PICK_VIEWPORT)
end

When("I draw a crossing lasso around the middle of the first box") do
  x, y = doc.camera.project([20, 15, 20], viewport: PICK_VIEWPORT)
  ring = (0...12).map { |k| [x + 6 * Math.cos(k * Math::PI / 6), y + 6 * Math.sin(k * Math::PI / 6)] }
  doc.selection.region(lasso: ring, crossing: true, viewport: PICK_VIEWPORT)
end

When("I touch a line across the second box") do
  y = (@b[0][1] + @b[1][1]) / 2.0
  doc.selection.region(touch: [[@b[0][0] - 10, y], [@b[1][0] + 10, y]], viewport: PICK_VIEWPORT)
end

When("I paint a dab with a radius of {int} px between the boxes") do |radius|
  x = (@a[1][0] + @b[0][0]) / 2.0
  y = (@a[0][1] + @a[1][1]) / 2.0
  doc.selection.region(paint: [[x, y]], radius: radius, viewport: PICK_VIEWPORT)
end

Given("the top face of the first box is picked") do
  @top = doc.query("face.normal.z > 0.9 and face.x < 30 mm").first
  doc.selection.pick([@top])
end

When("I grow the selection") do
  doc.selection.grow
end

When("I shrink the selection") do
  doc.selection.shrink
end

When("I pick the faces within {int}° of the top face of the first box") do |degrees|
  top = doc.query("face.normal.z > 0.9 and face.x < 30 mm").first
  doc.selection.within_angle(top, degrees)
end

When("I invert the selection") do
  doc.selection.invert
end

When("I select the elements connected to the selection") do
  doc.selection.connected(operator: :add)
end

Given("a third box of a different size") do
  doc.add_box(min: [0, 60, 0], size: [10, 10, 10], name: "Small")
end

When("I pick the bodies similar in size to the first box") do
  doc.selection.similar(@first.ref, by: :size, tolerance: 0.01)
end

Given("the sample torus") do
  @torus = doc.find(doc.load_sample("torus")["body"])
end

When("I pick the edge loop through an edge") do
  @seed = doc.query("edge.z > 0 mm").first
  doc.selection.edge_loop(@seed)
  @loop = doc.selection.count
end

When("I add the edge ring across the same edge") do
  doc.selection.edge_ring(@seed, operator: :replace)
  @ring = doc.selection.count
end

Then("the loop and the ring should hold {int} and {int} edges") do |a, b|
  expect([@loop, @ring]).to match_array([a, b])
end
