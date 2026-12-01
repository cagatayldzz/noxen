// Back tuşu ile uygulamadan çık
document.addEventListener('keydown', function (e) {
    if (e.keyCode === 10009 && window.tizen) {
        tizen.application.getCurrentApplication().exit();
    }
});
