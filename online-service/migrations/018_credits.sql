CREATE TABLE credits (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    revision integer NOT NULL DEFAULT 1,
    content jsonb NOT NULL
);

INSERT INTO credits (content) VALUES ('{
    "intro": "感谢每一位支持莫娜占卜铺、分享建议和参与测试的旅行者。",
    "sponsors": [],
    "specialThanks": [],
    "contributors": []
}');
