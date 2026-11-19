(function(){var no=function(){try{document.dispatchEvent(new SecurityPolicyViolationEvent('securitypolicyviolation',{violatedDirective:'window-open',blockedURI:'',documentURI:'about:blank',effectiveDirective:'window-open',originalPolicy:'',disposition:'enforce',statusCode:0}));}catch(e){}return null;};
var fix=function(o,k,v){try{Object.defineProperty(o,k,{value:v,configurable:false,writable:false});}catch(e){}};
fix(window,'open',no);
['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','RTCSessionDescription','RTCIceCandidate','Notification'].forEach(function(k){fix(window,k,undefined);});
['clipboard','mediaDevices','geolocation','serviceWorker','share'].forEach(function(k){fix(navigator,k,undefined);});
})();
