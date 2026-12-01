/* Material scrolls the sidebar to the current page, which can push the logo off the top. Start at the top instead. */
document$.subscribe(function () {
  function top() {
    var wrap = document.querySelector(".md-sidebar--primary .md-sidebar__scrollwrap");
    if (wrap) { wrap.scrollTop = 0; }
  }
  top();
  setTimeout(top, 100);
  setTimeout(top, 500);
});
