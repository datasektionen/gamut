foreground_color.addEventListener("input", function () {
  foreground_circle.style.backgroundColor = foreground_color.value;
});

background_color.addEventListener("input", function () {
  background_circle.style.backgroundColor = background_color.value;
});

highlight_color.addEventListener("input", function () {
  highlight_circle.style.backgroundColor = highlight_color.value;
});

icon_input.addEventListener("input", function () {
  icon_preview.src = icon_input.files[0] ? URL.createObjectURL(icon_input.files[0]) : "";
});

new_background_color.addEventListener("input", function () {
  new_background_circle.style.backgroundColor = background_color.value;
});

new_foreground_color.addEventListener("input", function () {
  new_foreground_circle.style.backgroundColor = new_foreground_color.value;
});

highlight_color.addEventListener("input", function () {
  highlight_circle.style.backgroundColor = new_highlight_color.value;
});

new_icon_input.addEventListener("input", function () {
  new_icon_preview.src = new_icon_input.files[0] ? URL.createObjectURL(new_icon_input.files[0]) : "";
});
