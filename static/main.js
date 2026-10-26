edit_foreground_color.addEventListener("input", function () {
  edit_foregound_circle.style.backgroundColor = edit_foreground_color.value;
});

edit_background_color.addEventListener("input", function () {
  edit_background_circle.style.backgroundColor = edit_background_color.value;
});

edit_highlight_color.addEventListener("input", function () {
  edit_highlight_circle.style.backgroundColor = edit_highlight_color.value;
});

edit_icon_input.addEventListener("input", function () {
  if (edit_icon_input.files[0]) {
    const reader = new FileReader();
    reader.onload = function(e) {
      edit_icon_preview.innerHTML = e.target.result;
    };
    reader.readAsDataURL(edit_icon_input.files[0]);
  }
});

new_foreground_color.addEventListener("input", function () {
  new_foregound_circle.style.backgroundColor = new_foreground_color.value;
});

new_background_color.addEventListener("input", function () {
  new_background_circle.style.backgroundColor = new_background_color.value;
});

new_highlight_color.addEventListener("input", function () {
  new_highlight_circle.style.backgroundColor = new_highlight_color.value;
});

new_icon_input.addEventListener("input", function () {
  new_icon_preview.src = new_icon_input.files[0] ? URL.createObjectURL(new_icon_input.files[0]) : "";
});
