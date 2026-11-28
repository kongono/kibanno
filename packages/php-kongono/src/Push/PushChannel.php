<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

enum PushChannel: string
{
    case Apns = 'apns';
    case Fcm = 'fcm';
    case WebPush = 'web_push';
}
