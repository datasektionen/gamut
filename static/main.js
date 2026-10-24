secondary_color.addEventListener("input", function () {
  secondary_circle.style.backgroundColor = secondary_color.value;
});

primary_color.addEventListener("input", function () {
  primary_circle.style.backgroundColor = primary_color.value;
});

highlight_color.addEventListener("input", function () {
  highlight_circle.style.backgroundColor = highlight_color.value;
});

icon_input.addEventListener("input", function () {
  icon_preview.src = icon_input.files[0] ? URL.createObjectURL(icon_input.files[0]) : "";
});

new_secondary_color.addEventListener("input", function () {
  new_secondary_circle.style.backgroundColor = new_secondary_color.value;
});

new_primary_color.addEventListener("input", function () {
  new_primary_circle.style.backgroundColor = new_primary_color.value;
});

highlight_color.addEventListener("input", function () {
  highlight_circle.style.backgroundColor = new_highlight_color.value;
});

new_icon_input.addEventListener("input", function () {
  new_icon_preview.src = new_icon_input.files[0] ? URL.createObjectURL(new_icon_input.files[0]) : "";
});
